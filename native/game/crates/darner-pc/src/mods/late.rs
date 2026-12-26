//! VISE, title plugins and what has to come behind them: the mods VOID's launcher has switched on that want the game's program itself. Ported from the
//! Classic engine's `mods.rs`.
//!
//! They come last, right before the game begins ([`start`]): what VISE changes in the program would otherwise stand where our own changes expect the
//! game's code. The launcher says what there is:
//!
//! - `VOID_MOD_VISE_ROOT`: the folder of a VISE bundle with its scripts and plugins; `VOID_VISE_LEGACY=1`: one from before 0.7.
//! - `VOID_MOD_TITLE_LIST`: a file with the path of a title plugin in each line (they export `bbc_mod_init`).
//! - `VOID_MOD_LAST`: a library that comes behind all of them.
//! - `VOID_BENCHMARK=1`: the Benchmark tab's run. VIrage's library, the only mod there is then, is handed the program first ([`measured`]).
use std::ffi::{CStr, OsStr};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use darner_pe::layout;
use windows_sys::Win32::Foundation::{GetLastError, HMODULE};
use windows_sys::Win32::System::LibraryLoader::{
    GetModuleHandleW, GetProcAddress, LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LoadLibraryExW,
};
use windows_sys::Win32::System::Memory::{PAGE_READWRITE, VirtualProtect};

/// How long the game waits for VISE to take hold of it.
const VISE_HAS: Duration = Duration::from_secs(10);
/// `SizeOfImage` in the optional header.
const SIZE_OF_IMAGE: usize = 56;

fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain([0]).collect()
}

/// Loads a library that finds those it needs beside itself. It stays.
fn library(path: &Path) -> Result<HMODULE, String> {
    let name = wide(path.as_os_str());
    // SAFETY: a text with an end.
    let module = unsafe { LoadLibraryExW(name.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS) };
    // SAFETY: a plain question.
    if module.is_null() { Err(format!("{} does not load (Windows error {})", path.display(), unsafe { GetLastError() })) } else { Ok(module) }
}

fn export(module: HMODULE, name: &CStr) -> Option<usize> {
    // SAFETY: a library that stays, a text with an end.
    unsafe { GetProcAddress(module, name.as_ptr().cast()) }.map(|f| f as usize)
}

/// The program describes itself as large as the game's own is: ours has two sections more ([`crate::system::program`]), and VISE up to 0.9.10, some
/// title plugins and mods that are only a library (Villain Wear) know the game's build by that size. Windows has read the header long ago.
///
/// # Safety
/// `base` is the process's own program, whose original was `size` large.
unsafe fn as_large_as_the_game(base: usize, size: u32) -> Result<(), String> {
    // SAFETY: the first page of an image holds its headers.
    let head = unsafe { std::slice::from_raw_parts(base as *const u8, 0x1000) };
    let at = base + layout::optional_header_offset(head).ok_or("the program's header is cut short")? + SIZE_OF_IMAGE;
    let mut old = 0;
    // SAFETY: four bytes of the program's header, which nobody else writes.
    unsafe {
        if VirtualProtect(at as *const _, 4, PAGE_READWRITE, &mut old) == 0 {
            return Err(format!("the program's header stays as it is: {}", std::io::Error::last_os_error()));
        }
        (at as *mut u32).write_unaligned(size);
        VirtualProtect(at as *const _, 4, old, &mut old);
    }
    Ok(())
}

/// The first words of what VISE says of itself (`vise_core_status_info_t`): the same in every version since 0.5.
#[repr(C)]
#[derive(Default)]
struct Status {
    size: u32,
    state: i32,
    loaded: u32,
    failed: u32,
    image: u64,
}

const _: () = assert!(size_of::<Status>() == 24);

/// What to make of an answer: `Ok(None)` is to be asked again.
fn heard(status: &Status, base: usize) -> Result<Option<(u32, u32)>, String> {
    match status.state {
        0 | 1 => Ok(None),
        2 if status.image != base as u64 => Err("it took hold of another program".into()),
        2 => Ok(Some((status.loaded, status.failed))),
        3 => Err("it says it failed (its log is vise.log in its folder)".into()),
        n => Err(format!("it is in a state we do not know ({n})")),
    }
}

/// Starts VISE and waits until it has taken hold of the game.
fn vise(root: &Path, base: usize, legacy: bool) -> Result<(), String> {
    if !root.is_absolute() {
        return Err(format!("{} is no whole path", root.display()));
    }
    let module = library(&root.join("vise_core.dll"))?;
    let (bootstrap, status) = export(module, c"vise_core_bootstrap").zip(export(module, c"vise_core_get_status")).ok_or("this version of it cannot be started from here")?;
    let root_text = wide(root.as_os_str());
    // SAFETY: the two exports by VISE's header (`core_runtime.h`); a text with an end, and a place as large as it says.
    let (bootstrap, status) = unsafe {
        (std::mem::transmute::<usize, unsafe extern "C" fn(*const u16) -> i32>(bootstrap), std::mem::transmute::<usize, unsafe extern "C" fn(*mut Status) -> i32>(status))
    };
    // SAFETY: as above.
    if unsafe { bootstrap(root_text.as_ptr()) } == 0 {
        return Err("it does not start".into());
    }
    let since = Instant::now();
    while since.elapsed() < VISE_HAS {
        let mut now = Status { size: size_of::<Status>() as u32, ..Default::default() };
        // SAFETY: as above.
        if unsafe { status(&mut now) } == 0 || now.size as usize != size_of::<Status>() {
            return Err("it does not say how it is".into());
        }
        if let Some((loaded, failed)) = heard(&now, base)? {
            // (Versions before 0.7 say so before their hook is in place.)
            let log = if legacy { std::fs::read_to_string(root.join("vise.log")).unwrap_or_default() } else { String::new() };
            if log.contains("script-thread inline hook skipped") {
                return Err("it could not hook the game's scripts".into());
            }
            if !legacy || log.contains("script-thread inline hook installed at ") {
                tracing::info!("mods: VISE has the game after {} ms: {loaded} plugins, {failed} failed", since.elapsed().as_millis());
                return Ok(());
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Err(format!("it did not take hold of the game within {} seconds", VISE_HAS.as_secs()))
}

/// Starts the title plugins.
fn title(list: &Path, base: usize) -> Result<(), String> {
    let tls = darner_loader::title_tls_index().ok_or("the game has no memory of its own for each thread")?;
    // (Somebody else's proxy has the same plugins already.)
    let proxy = wide(OsStr::new("xinput1_4.dll"));
    // SAFETY: a text with an end.
    let proxy = unsafe { GetModuleHandleW(proxy.as_ptr()) };
    if !proxy.is_null() && export(proxy, c"bbc_loader_active").is_some() {
        return Err("another loader of such plugins is at work already".into());
    }
    let text = std::fs::read_to_string(list).map_err(|e| format!("{}: {e}", list.display()))?;
    let mut failed = Vec::new();
    for path in super::listed(&text) {
        let start = library(&path).and_then(|module| export(module, c"bbc_mod_init").ok_or_else(|| format!("{} has no beginning", path.display())));
        match start {
            Ok(start) => {
                tracing::info!("mods: title plugin {}", path.display());
                // SAFETY: what such a plugin's beginning is: the game's program and its slot. Nothing of the game has run yet.
                unsafe { std::mem::transmute::<usize, unsafe extern "C" fn(usize, u32)>(start)(base, tls) };
            }
            Err(why) => failed.push(why),
        }
    }
    if failed.is_empty() { Ok(()) } else { Err(failed.join("; ")) }
}

/// What VIrage's library is told of the program (its `TitleInfo`).
#[repr(C)]
#[allow(dead_code)] // (It is read over there.)
struct TitleInfo {
    size: u32,
    version: u32,
    base: usize,
    image: u64,
    path: *const u16,
}

const _: () = assert!(size_of::<TitleInfo>() == 32);

/// Hands the program to VIrage's library, which starts the game in the world, flies the camera and counts the frames. [`super::load_mods`] loaded it from
/// `VOID_MOD_LIST`, and it is waiting: it would look for the game by the size of the file, and would change it while the game runs already.
fn measured(base: usize, size: u32) -> Result<(), String> {
    let list = std::env::var_os("VOID_MOD_LIST").ok_or("the launcher named no library")?;
    let text = std::fs::read_to_string(&list).map_err(|e| format!("{}: {e}", Path::new(&list).display()))?;
    for path in super::listed(&text) {
        let module = library(&path)?;
        let Some(begin) = export(module, c"victory_on_title_mapped") else { continue };
        let title = TitleInfo { size: size_of::<TitleInfo>() as u32, version: 1, base, image: size.into(), path: std::ptr::null() };
        // SAFETY: the export as VIrage describes it; the structure lives through the call, and nothing of the game has run yet.
        return match unsafe { std::mem::transmute::<usize, unsafe extern "C" fn(*const TitleInfo) -> i32>(begin)(&title) } {
            0 => Ok(()),
            n => Err(format!("{} does not take this program ({n})", path.display())),
        };
    }
    Err("VIrage's library is not among the mods".into())
}

/// Starts all of them, in order: VISE, the title plugins, the last one. What fails leaves out what comes behind it; the game begins all the same.
///
/// The program's size is put right even if there is none of them: a mod of [`super::load_mods`] may be waiting for the game it knows.
///
/// # Safety
/// `base` is the process's own program, whose original was `size` large; all of ours is in place, and nothing of the game has run.
pub(crate) unsafe fn start(base: usize, size: u32) {
    if std::env::var("DARNER_NO_MODS").is_ok_and(|v| v.trim() == "1") {
        return;
    }
    let named = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    // (Before the size is put right: VIrage's library looks for a program of that size, and is to have this one from here.)
    if super::benchmark() {
        match measured(base, size) {
            Ok(()) => tracing::info!("mods: VIrage has the game"),
            Err(why) => {
                // (Nothing would ever fly the route: the run is to end now and not half an hour later.)
                tracing::error!("mods: the benchmark cannot start: {why}");
                crate::system::gone(1);
            }
        }
    }
    // SAFETY: by contract.
    if let Err(why) = unsafe { as_large_as_the_game(base, size) } {
        tracing::warn!("mods: {why}");
    }
    if let Some(root) = named("VOID_MOD_VISE_ROOT")
        && let Err(why) = vise(&root, base, named("VOID_VISE_LEGACY").is_some())
    {
        tracing::warn!("mods: VISE: {why}. Its scripts and the mods behind it are left out this time");
        eprintln!("[VOID] VISE mods are off this time: {why}");
        return;
    }
    if let Some(list) = named("VOID_MOD_TITLE_LIST")
        && let Err(why) = title(&list, base)
    {
        tracing::warn!("mods: title plugins: {why}. The mods behind them are left out this time");
        eprintln!("[VOID] Title script mods: {why}");
        return;
    }
    if let Some(last) = named("VOID_MOD_LAST") {
        match library(&last) {
            Ok(_) => tracing::info!("mods: {} (the last)", last.display()),
            Err(why) => tracing::warn!("mods: {why}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vise_is_waited_for_until_it_has_this_program() {
        let says = |state, image| heard(&Status { state, image, loaded: 3, failed: 1, ..Default::default() }, 0x1000);
        assert_eq!([says(0, 0), says(1, 0)], [Ok(None), Ok(None)]);
        assert_eq!(says(2, 0x1000), Ok(Some((3, 1))));
        assert!(says(2, 0x2000).is_err() && says(3, 0).is_err() && says(9, 0).is_err());
    }

    #[test]
    fn the_program_says_the_size_it_is_told_to() {
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, VirtualAlloc};
        let mut head = vec![0u8; 0x1000];
        head[..2].copy_from_slice(b"MZ");
        head[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        head[0x80..0x84].copy_from_slice(b"PE\0\0");
        let at = layout::optional_header_offset(&head).unwrap() + SIZE_OF_IMAGE;
        // SAFETY: memory of our own.
        unsafe {
            let base = VirtualAlloc(std::ptr::null(), 0x1000, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE).cast::<u8>();
            std::ptr::copy_nonoverlapping(head.as_ptr(), base, head.len());
            let mut old = 0;
            VirtualProtect(base.cast(), 0x1000, windows_sys::Win32::System::Memory::PAGE_READONLY, &mut old);
            as_large_as_the_game(base as usize, 184_995_840).unwrap();
            assert_eq!(base.add(at).cast::<u32>().read_unaligned(), 184_995_840);
        }
    }

    #[test]
    fn a_folder_without_vise_is_said_so() {
        let none = std::env::temp_dir().join("void-no-vise-here");
        assert!(vise(&none, 0, false).unwrap_err().contains("vise_core.dll"));
        assert!(vise(Path::new("somewhere"), 0, false).is_err());
    }
}
