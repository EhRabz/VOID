//! A place in the program for a function of ours, also where somebody else has one there already.
//!
//! Mods want the program as it was (VISE compares the beginning of what it hooks), so the phone comes behind them: where the first bytes are the
//! game's, ours goes there as everywhere else; where they are a jump, that jump's end is what ours calls on. Only whole jumps that always jump are
//! known; everything else is left alone.
use std::sync::atomic::{AtomicUsize, Ordering};

use windows_sys::Win32::System::Memory::*;

/// `ours` in the place of the function at `site`, which begins with `entry`; what is to be called instead goes to `original`.
///
/// # Safety
/// `site` is a function in the program, which nobody runs yet; `ours` has its signature.
pub(super) unsafe fn hook(site: usize, entry: &[u8], ours: usize, original: &AtomicUsize) -> Result<(), String> {
    // SAFETY: the caller's; copied, so that the loader compares it with something of its own.
    let code = unsafe { (site as *const [u8; 14]).read_unaligned() };
    let same = entry.len().min(code.len());
    if code[..same] == entry[..same] {
        // SAFETY: the caller's; the bytes are compared.
        return unsafe { darner_loader::detour(site, entry, &[], ours, original) }.map_err(|e| e.to_string());
    }
    let (next, len) = previous(site, &code).ok_or("somebody changed the function in a way that is not known here; it is left alone")?;
    if next == ours || (site..site + code.len()).contains(&next) || !runs(next) {
        return Err("the jump somebody put there leads nowhere; it is left alone".into());
    }
    original.store(next, Ordering::Release);
    // SAFETY: the caller's; only the jump that was just read is replaced.
    unsafe { darner_loader::replace(site, &code[..len], ours) }.map_err(|e| {
        original.store(0, Ordering::Release);
        e.to_string()
    })?;
    tracing::info!("VOID phone: +{len} bytes at {} are behind another mod's hook", darner_loader::locate(site));
    Ok(())
}

/// Where the jump `code` at `site` goes, and how long it is.
fn previous(site: usize, code: &[u8]) -> Option<(usize, usize)> {
    match code {
        [0xe9, a, b, c, d, ..] => {
            let offset = i32::from_le_bytes([*a, *b, *c, *d]);
            Some((site.checked_add(5)?.checked_add_signed(offset as isize)?, 5))
        }
        [0xff, 0x25, 0, 0, 0, 0, ..] => Some((usize::from_le_bytes(code.get(6..14)?.try_into().ok()?), 14)),
        [0x48, 0xb8, ..] if code.get(10..12) == Some(&[0xff, 0xe0][..]) => Some((usize::from_le_bytes(code.get(2..10)?.try_into().ok()?), 12)),
        _ => None,
    }
}

/// Whether there is code at an address.
fn runs(address: usize) -> bool {
    if address < 0x10000 {
        return false;
    }
    // SAFETY: a plain question about any address; the structure is ours.
    let info = unsafe {
        let mut info: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
        let size = size_of_val(&info);
        if VirtualQuery(address as *const _, &mut info, size) != size {
            return false;
        }
        info
    };
    info.State == MEM_COMMIT
        && info.Protect & PAGE_GUARD == 0
        && matches!(info.Protect & 0xff, PAGE_EXECUTE | PAGE_EXECUTE_READ | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jumps_that_always_jump_are_known() {
        assert_eq!(previous(100, &[0xe9, 15, 0, 0, 0]), Some((120, 5)));
        assert_eq!(previous(100, &[0xe9, 246, 255, 255, 255]), Some((95, 5)));
        let dest = 0x7fff_1234_5678usize;
        let mut indirect = vec![0xff, 0x25, 0, 0, 0, 0];
        indirect.extend_from_slice(&dest.to_le_bytes());
        assert_eq!(previous(100, &indirect), Some((dest, 14)));
        let mut absolute = vec![0x48, 0xb8];
        absolute.extend_from_slice(&dest.to_le_bytes());
        absolute.extend_from_slice(&[0xff, 0xe0]);
        assert_eq!(previous(100, &absolute), Some((dest, 12)));
        absolute[11] = 0xd0;
        assert_eq!(previous(100, &absolute), None);
        assert_eq!(previous(100, &indirect[..13]), None);
        assert_eq!(previous(100, &[0xe9]), None);
        assert_eq!(previous(100, &[0xe8, 0, 0, 0, 0]), None);
    }

    /// A function that adds one, with room behind it, in memory of its own.
    fn function(code: &[u8]) -> usize {
        // SAFETY: fresh memory, larger than what is written; it stays.
        unsafe {
            let at = VirtualAlloc(std::ptr::null(), 4096, MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE);
            assert!(!at.is_null());
            std::ptr::copy_nonoverlapping(code.as_ptr(), at.cast(), code.len());
            at as usize
        }
    }

    // push rbx; sub rsp, 20h; lea eax, [rcx + 1]; nop x8; add rsp, 20h; pop rbx; ret
    const CODE: &[u8] = &[0x53, 0x48, 0x83, 0xec, 0x20, 0x8d, 0x41, 0x01, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x48, 0x83, 0xc4, 0x20, 0x5b, 0xc3];
    type Fn1 = extern "system" fn(u32) -> u32;
    fn call(at: usize, n: u32) -> u32 {
        // SAFETY: functions of the tests with this signature.
        let f = unsafe { std::mem::transmute::<usize, Fn1>(at) };
        f(n)
    }

    #[test]
    fn ours_goes_in_front_of_the_games_and_of_another_mods() {
        static FIRST: AtomicUsize = AtomicUsize::new(0);
        static SECOND: AtomicUsize = AtomicUsize::new(0);
        extern "system" fn first(n: u32) -> u32 {
            10 * call(FIRST.load(Ordering::Acquire), n)
        }
        extern "system" fn second(n: u32) -> u32 {
            100 + call(SECOND.load(Ordering::Acquire), n)
        }
        let at = function(CODE);
        assert_eq!(call(at, 1), 2);
        // SAFETY: a function of the test's that nobody runs meanwhile.
        unsafe {
            hook(at, &CODE[..8], first as *const () as usize, &FIRST).unwrap();
            assert_eq!(call(at, 1), 20);
            hook(at, &CODE[..8], second as *const () as usize, &SECOND).unwrap();
        }
        assert_eq!(call(at, 1), 120);
    }

    #[test]
    fn a_mods_own_kind_of_jump_is_followed_and_anything_else_left_alone() {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        extern "system" fn theirs(n: u32) -> u32 {
            n + 1000
        }
        extern "system" fn ours(n: u32) -> u32 {
            1 + call(NEXT.load(Ordering::Acquire), n)
        }
        // As VISE writes it: jmp [rip], the address, nops.
        let mut code = vec![0xff, 0x25, 0, 0, 0, 0];
        code.extend_from_slice(&(theirs as *const () as usize).to_le_bytes());
        code.extend_from_slice(&[0x90; 5]);
        let at = function(&code);
        // SAFETY: as above.
        unsafe { hook(at, CODE, ours as *const () as usize, &NEXT) }.unwrap();
        assert_eq!(call(at, 1), 1002);

        static NONE: AtomicUsize = AtomicUsize::new(0);
        let other = function(&[0x90; 32]);
        // SAFETY: as above.
        assert!(unsafe { hook(other, CODE, ours as *const () as usize, &NONE) }.is_err());
        // SAFETY: memory of the test's.
        assert_eq!((unsafe { *(other as *const [u8; 14]) }, NONE.load(Ordering::Relaxed)), ([0x90; 14], 0));
    }
}
