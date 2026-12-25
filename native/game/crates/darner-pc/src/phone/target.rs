//! The texture the game's phone is drawn on, from the one who asks for it.
//!
//! A script asks the engine for a target of a width, a height and a format to draw its phone's screen on, and says whether it is to lie in the memory
//! the engine keeps for a phone. The engine keeps such targets with its others, and makes their textures in one function when they are wanted. That
//! function is watched here, so the renderer knows the phone by the texture itself, whatever its size and format are.
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::*};
use std::sync::{Mutex, PoisonError};

use crate::title::get;

/// `(target) -> bool`: the target's texture and its view are made, if they are not there.
const WANTED: usize = 0x87_6250;
/// `push rsi; sub rsp, 0x30; mov rax, [rcx + 0x40]`
const ENTRY: &[u8] = &[0x56, 0x48, 0x83, 0xEC, 0x30, 0x48, 0x8B, 0x41, 0x40];
/// What a target of the engine's has where.
const TEXTURE: usize = 0x40;
/// 0: one of the engine's own. 1: a script's, in the memory for a phone. 2: a script's.
const WHOSE: usize = 0x71;
/// A texture's width and height.
const SIZE: usize = 0x38;

/// A texture a script asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Asked {
    pub(crate) size: [u16; 2],
    /// It lies in the memory the engine keeps for a phone.
    pub(crate) phones: bool,
    /// Later ones have higher numbers, from 1 on.
    pub(crate) number: u64,
}

/// So many of the last ones are known.
const KEPT: usize = 8;
/// The engine's textures, 0 for none, and what is known of each.
static TEXTURES: [AtomicUsize; KEPT] = [const { AtomicUsize::new(0) }; KEPT];
static ASKED: Mutex<[Option<Asked>; KEPT]> = Mutex::new([None; KEPT]);
static NUMBER: AtomicU64 = AtomicU64::new(0);
static ORIGINAL: AtomicUsize = AtomicUsize::new(0);

/// What a script asked for when it got this texture of the engine's.
#[inline]
pub(crate) fn asked(texture: usize) -> Option<Asked> {
    let i = TEXTURES.iter().position(|t| texture != 0 && t.load(Acquire) == texture)?;
    ASKED.lock().unwrap_or_else(PoisonError::into_inner)[i]
}

/// All that is known, the last one first.
pub(crate) fn all() -> Vec<Asked> {
    let mut all: Vec<Asked> = ASKED.lock().unwrap_or_else(PoisonError::into_inner).iter().flatten().copied().collect();
    all.sort_unstable_by_key(|a| std::cmp::Reverse(a.number));
    all
}

/// A script has this texture. `true`: that is news.
pub(crate) fn note(texture: usize, size: [u16; 2], phones: bool) -> bool {
    let mut all = ASKED.lock().unwrap_or_else(PoisonError::into_inner);
    let there = TEXTURES.iter().position(|t| t.load(Relaxed) == texture);
    if there.is_some_and(|i| all[i].is_some_and(|a| (a.size, a.phones) == (size, phones))) {
        return false;
    }
    // (In the place of what was at the same address, else of the oldest.)
    let i = there.unwrap_or_else(|| (0..KEPT).min_by_key(|&i| all[i].map_or(0, |a| a.number)).unwrap_or(0));
    all[i] = Some(Asked { size, phones, number: NUMBER.fetch_add(1, Relaxed) + 1 });
    TEXTURES[i].store(texture, Release);
    true
}

extern "system" fn wanted(target: usize) -> u32 {
    // SAFETY: the engine's function, called as it was, with its own target: alive, and this thread's to change until it returns.
    unsafe {
        let original: extern "system" fn(usize) -> u32 = std::mem::transmute(ORIGINAL.load(Acquire));
        let there = original(target);
        let (whose, texture) = (get::<u8>(target + WHOSE), get::<usize>(target + TEXTURE));
        if matches!(whose, 1 | 2) && texture != 0 {
            let size: [u16; 2] = get(texture + SIZE);
            if note(texture, size, whose == 1) {
                tracing::info!("VOID phone: a script draws on a texture of its own: {}x{}{}", size[0], size[1], if whose == 1 { ", in the phone's memory" } else { "" });
            }
        }
        there
    }
}

/// Whether the function is what is counted on. Without it the phone is known by its size alone.
///
/// # Safety
/// `base` is where the program of [`crate::title::BUILD`] is mapped; nothing of it runs yet.
pub(super) unsafe fn verify(base: usize) -> bool {
    // SAFETY: inside the program.
    let same = unsafe { std::slice::from_raw_parts((base + WANTED) as *const u8, ENTRY.len()) } == ENTRY;
    if !same {
        tracing::warn!("VOID phone: the engine's function for a script's target is another; the phone is known by its size alone");
    }
    same
}

/// # Safety
/// As [`verify`], which said yes.
pub(super) unsafe fn install(base: usize) {
    // SAFETY: the caller's.
    if let Err(why) = unsafe { super::hook::hook(base + WANTED, ENTRY, wanted as *const () as usize, &ORIGINAL) } {
        tracing::warn!("VOID phone: a script's target: {why}");
    }
}

/// Held by each test that changes what is known.
#[cfg(test)]
pub(crate) static ONE: Mutex<()> = Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scripts_textures_are_known_until_others_come() {
        let _one = ONE.lock();
        assert!(note(0xa000, [512, 1024], true) && !note(0xa000, [512, 1024], true));
        let first = asked(0xa000).expect("known");
        assert_eq!((first.size, first.phones), ([512, 1024], true));
        assert_eq!((asked(0), asked(0xb000)), (None, None));
        // Another one where the first was.
        assert!(note(0xa000, [720, 1440], false));
        assert!(asked(0xa000).is_some_and(|a| a.size == [720, 1440] && !a.phones && a.number > first.number));
        for i in 1..=KEPT {
            assert!(note(0xa000 + 0x100 * i, [64, 64], false));
        }
        assert_eq!(asked(0xa000), None);
        assert!(all().len() == KEPT && all()[0].number > all()[1].number);
    }

    /// The engine's function as it was: it makes a texture for a target that has none.
    extern "system" fn makes(target: usize) -> u32 {
        static TEXTURE_OBJECT: [u64; 8] = [0, 0, 0, 0, 0, 0, 0, 640 | 1280 << 16];
        // SAFETY: the test's own target.
        unsafe { crate::title::put(target + TEXTURE, TEXTURE_OBJECT.as_ptr() as usize) };
        1
    }

    #[test]
    fn the_engine_is_heard_when_it_makes_a_scripts_texture() {
        let _one = ONE.lock();
        ORIGINAL.store(makes as *const () as usize, Release);
        let mut target = [0u8; 0x90];
        let at = target.as_mut_ptr() as usize;
        let known = || all().iter().any(|a| a.size == [640, 1280]);
        // One of the engine's own; then a script's.
        assert!(wanted(at) == 1 && !known());
        target[WHOSE] = 2;
        assert!(wanted(at) == 1 && known());
    }
}
