//! The pipelines made before play: the game's program once more, told to compile everything it lacks and to end (`DARNER_PC_RENDER_COMPILE`;
//! `native/docs/PC_RENDER.md`, "Pipelines before play"). It has to be that program at that path, for Windows keeps half of the work for the path alone.
//!
//! How far it is stands in a page of memory it shares with this process ([`Sheet`]), which prints it for the launcher's bar. Whoever ends this
//! process, ends the compiling: what is made is kept, and the next time goes on there.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP_READ, FILE_MAP_WRITE, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile, PAGE_READWRITE, UnmapViewOfFile,
};
use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE};

/// Says for which card, driver, runtime and programs everything was made.
const DONE: &str = "prepared.txt";
/// The lists of the engine's pipelines in the cache: what the native program saw it create.
const LISTS: [&str; 1] = ["pipelines/pc/created.bin"];
/// What they grow by in a session that met something new here and there; the program itself sees to that much (some 600 bytes a pipeline).
pub(super) const LITTLE: u64 = 512 << 10;
/// What it takes on the cache's disk, and what the game's program leaves free there itself.
const ROOM: u64 = 7 << 30;
/// How long the compiler has to end what it has begun; and until the first number comes, how long nothing may be heard (`native/`'s `prepare.rs`).
const PATIENCE: Duration = Duration::from_secs(12);
const SILENT: Duration = Duration::from_secs(120);
const LOOK: Duration = Duration::from_millis(200);

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x4000;

/// Another one has everything looked at once more. (2: before 2.0.4 the finished half was not kept on PCs set up for developers.)
const ROUND: &str = "2";

/// What the pipelines are made for.
fn name(card: &str, folder: &Path) -> String {
    let file = |name: &str| {
        let is = std::fs::metadata(folder.join(name)).ok();
        let time = is.as_ref().and_then(|m| m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |t| t.as_nanos());
        format!("{} {time}", is.map_or(0, |m| m.len()))
    };
    let of = [ROUND, card, &folder.to_string_lossy(), &file("render.pack"), &file("render.pipelines"), &file("D3D12/D3D12Core.dll")].join("\n");
    blake3::hash(of.as_bytes()).to_hex().to_string()
}

/// One round of compiling.
#[derive(Clone)]
pub(super) struct Job {
    pub(super) program: PathBuf,
    /// 1: all of the processor's threads but two.
    pub(super) threads: usize,
    pub(super) log: Option<PathBuf>,
    /// The card and its driver ([`super::card`]).
    pub(super) card: String,
    pub(super) cache: PathBuf,
}

impl Job {
    fn folder(&self) -> &Path {
        self.program.parent().unwrap_or(Path::new("."))
    }

    fn lists(&self) -> impl Iterator<Item = u64> {
        let all = [self.folder().join(super::making::LIST)].into_iter().chain(LISTS.map(|list| self.cache.join(list)));
        all.map(|list| std::fs::metadata(list).map_or(0, |m| m.len()))
    }

    /// (Somebody may have emptied the cache since. The game's program looks closer by itself.)
    pub(super) fn is_done(&self) -> bool {
        let note = std::fs::read_to_string(self.folder().join(DONE)).unwrap_or_default();
        let known = note.trim().split_once(' ').filter(|(of, _)| *of == name(&self.card, self.folder())).and_then(|(_, bytes)| bytes.parse::<u64>().ok());
        known.is_some_and(|bytes| self.lists().sum::<u64>() <= bytes + LITTLE)
            && std::fs::metadata(self.cache.join("pipelines/pc/pipelines.list")).is_ok_and(|list| list.len() > 0)
    }

    pub(super) fn no_room(&self) -> Option<String> {
        std::fs::create_dir_all(&self.cache).ok()?;
        let free = super::free(&self.cache).filter(|free| *free < ROOM)?;
        Some(format!("that takes {} on the disk of {}, and {} are free", super::gigabytes(ROOM), self.cache.display(), super::gigabytes(free)))
    }

    /// Has everything compiled that is missing; whether nothing is, afterwards, which is written down then.
    /// `tell` hears how much of how much is done, by what it costs. `around`: gives the program its folders.
    pub(super) fn compile(&self, around: &dyn Fn(&mut Command) -> Result<()>, tell: &dyn Fn(u64, u64)) -> Result<bool> {
        let mut other = Command::new(&self.program);
        around(&mut other)?;
        other.env("DARNER_PC_RENDER_COMPILE", self.threads.to_string());
        if let Some(log) = &self.log {
            other.env("DARNER_LOG_FILE", log);
        }
        other.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS);
        let of = format!("{} {}", name(&self.card, self.folder()), self.lists().sum::<u64>());
        let whole = with_sheet(other, &|far| {
            tell(far.done.into(), far.work.into());
            true
        })?;
        if whole {
            super::put(&self.folder().join(DONE), of.as_bytes())?;
        }
        Ok(whole)
    }
}

// ---- What the two processes tell each other ----------------------------------------------------------------------------------------------

/// How far it is: how many pipelines were looked at, how many are missing and made, and the same two by what they cost.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Far {
    looked: u32,
    missing: u32,
    made: u32,
    work: u32,
    done: u32,
}

/// The page as `native/`'s `render/prepare.rs` has it: both have to be the same.
#[repr(C)]
struct Sheet {
    far: [AtomicU32; 5],
    stop: AtomicU32,
    whole: AtomicU32,
    /// The names of the driver's files, which the game's program asks for itself.
    len: AtomicU32,
    text: [AtomicU8; 16 << 10],
}

/// Where the program looks for the page's handle and that of the process that started it.
const SHARED: &str = "HUSTLER_SHARED";

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: ours, once.
        unsafe { CloseHandle(self.0) };
    }
}

struct Shared {
    memory: Handle,
    at: *const Sheet,
}

impl Shared {
    fn new() -> Result<Shared> {
        let inherited = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: std::ptr::null_mut(), bInheritHandle: 1 };
        // SAFETY: a plain creation: memory without a file or a name, all noughts.
        let memory = unsafe { CreateFileMappingW(INVALID_HANDLE_VALUE, &inherited, PAGE_READWRITE, 0, size_of::<Sheet>() as u32, std::ptr::null()) };
        if memory.is_null() {
            return Err(std::io::Error::last_os_error()).context("memory for two processes");
        }
        let memory = Handle(memory);
        // SAFETY: a view of all of it.
        let at = unsafe { MapViewOfFile(memory.0, FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, size_of::<Sheet>()) }.Value;
        if at.is_null() {
            return Err(std::io::Error::last_os_error()).context("memory for two processes");
        }
        Ok(Shared { memory, at: at.cast() })
    }

    fn sheet(&self) -> &Sheet {
        // SAFETY: a view as large as a sheet, there as long as this; it is all atomics, for which any bytes will do.
        unsafe { &*self.at }
    }

    fn far(&self) -> Far {
        let [looked, missing, made, work, done] = std::array::from_fn(|i| self.sheet().far[i].load(Ordering::Acquire));
        Far { looked, missing, made, work, done }
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        // SAFETY: the view made in `new`, once.
        unsafe { UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: self.at.cast_mut().cast() }) };
    }
}

/// Runs the process that compiles to its end. `look` hears what is new and says whether to go on (it is asked again and again). Whether nothing is missing then.
fn with_sheet(mut other: Command, look: &dyn Fn(Far) -> bool) -> Result<bool> {
    let shared = Shared::new()?;
    // SAFETY: a handle of this process that says no more than whether it still runs; one started from here on can have it.
    let own = Handle(unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 1, std::process::id()) });
    if own.0.is_null() {
        return Err(std::io::Error::last_os_error()).context("a handle of this process");
    }
    other.env(SHARED, format!("{},{}", shared.memory.0 as usize, own.0 as usize));
    let mut other = other.spawn().context("starting the program that makes the pipelines")?;
    let (mut last, mut heard, mut stopped, mut hung) = (None, Instant::now(), None::<Instant>, false);
    let ended = loop {
        if let Some(ended) = other.try_wait()? {
            break ended;
        }
        let far = shared.far();
        if last != Some(far) {
            (last, heard) = (Some(far), Instant::now());
        }
        if !look(far) && stopped.is_none() {
            shared.sheet().stop.store(1, Ordering::Release);
            stopped = Some(Instant::now());
        }
        hung |= far.missing == 0 && heard.elapsed() > SILENT;
        if hung || stopped.is_some_and(|since| since.elapsed() > PATIENCE) {
            let _ = other.kill();
        }
        std::thread::sleep(LOOK);
    };
    look(shared.far());
    if hung {
        bail!("nothing was heard of the program that makes the pipelines for {} s", SILENT.as_secs());
    }
    if !ended.success() && stopped.is_none() {
        bail!("the program that makes the pipelines ended with {ended}");
    }
    Ok(shared.sheet().whole.load(Ordering::Acquire) != 0)
}

#[cfg(test)]
mod tests {
    use super::super::tests::Scratch;
    use super::*;
    use std::cell::RefCell;

    fn job(at: &Path) -> Job {
        Job { program: at.join("native/void-game.exe"), threads: 9, log: None, card: "card one".into(), cache: at.join("cache") }
    }

    #[test]
    fn done_is_for_this_card_and_these_files_and_an_empty_cache_is_not() {
        let at = Scratch::new("done");
        let (job, folder) = (job(&at.0), at.0.join("native"));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::create_dir_all(at.0.join("cache/pipelines/pc")).unwrap();
        std::fs::write(at.0.join("cache").join(LISTS[0]), b"VICPSOS1 and more").unwrap();
        std::fs::write(folder.join(DONE), format!("{} 17", name("card one", &folder))).unwrap();
        assert!(!job.is_done());
        std::fs::write(at.0.join("cache/pipelines/pc/pipelines.list"), b"x").unwrap();
        assert!(job.is_done());
        // A session that met a few more changes nothing; the first one, which met them all, does.
        std::fs::write(at.0.join("cache").join(LISTS[0]), vec![0; 100 << 10]).unwrap();
        assert!(job.is_done());
        std::fs::write(at.0.join("cache").join(LISTS[0]), vec![0; 1 << 20]).unwrap();
        assert!(!job.is_done());
        std::fs::write(at.0.join("cache").join(LISTS[0]), b"VICPSOS1 and more").unwrap();
        assert!(!Job { card: "card two".into(), ..job }.is_done());
        let before = name("card", &folder);
        assert_eq!(before, name("card", &folder));
        assert_ne!(before, name("card, driver 2", &folder));
        std::fs::write(folder.join("render.pack"), b"x").unwrap();
        assert_ne!(before, name("card", &folder));
    }

    /// The other process of the test below: this test program once more, which does what the game's does with the page.
    #[test]
    fn stands_in_for_the_program_that_compiles() {
        let Ok(how) = std::env::var("DARNER_TEST_COMPILES") else { return };
        let handle = std::env::var(SHARED).unwrap().split_once(',').unwrap().0.parse::<usize>().unwrap();
        // SAFETY: the handle this process inherited, and a view of all of it.
        let sheet = unsafe { &*MapViewOfFile(handle as HANDLE, FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, size_of::<Sheet>()).Value.cast::<Sheet>() };
        for made in 0..=4 {
            [100, 4, made, 40, made * 10].iter().zip(&sheet.far).for_each(|(n, to)| to.store(*n, Ordering::Release));
            std::thread::sleep(Duration::from_millis(500));
            if sheet.stop.load(Ordering::Acquire) != 0 {
                return;
            }
        }
        assert_ne!(how, "fails");
        sheet.whole.store(1, Ordering::Release);
    }

    #[test]
    fn the_other_process_says_how_far_it_is_and_stops_when_asked() {
        let other = |how: &str| {
            let mut other = Command::new(std::env::current_exe().unwrap());
            other.args(["--exact", "prepare::tests::stands_in_for_the_program_that_compiles"]).env("DARNER_TEST_COMPILES", how);
            other.stdout(Stdio::null()).stderr(Stdio::null());
            other
        };
        let heard = RefCell::new(Vec::new());
        assert!(with_sheet(other("all"), &|far| (heard.borrow_mut().push(far), true).1).unwrap());
        assert_eq!(heard.borrow().last(), Some(&Far { looked: 100, missing: 4, made: 4, work: 40, done: 40 }));
        assert!(heard.borrow().iter().any(|far| far.made == 2));
        assert!(!with_sheet(other("all"), &|far| far.made < 1).unwrap());
        assert!(with_sheet(other("fails"), &|_| true).is_err());
    }
}
