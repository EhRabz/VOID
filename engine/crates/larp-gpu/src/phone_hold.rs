//! The character holds the phone sideways while a program shows on it sideways (`phone_hold/hold.cpp`, the same as the native engine's).
use std::ffi::c_char;
use std::sync::atomic::{AtomicBool, Ordering::*};

unsafe extern "C" {
    fn void_hold_verify(image: usize) -> i32;
    fn void_hold_install() -> i32;
    fn void_hold_want(on: i32);
    fn void_hold_due() -> i32;
    fn void_hold_step();
    fn void_hold_state() -> i32;
    fn void_hold_news(out: *mut c_char, room: i32) -> i32;
}

static CHECKED: AtomicBool = AtomicBool::new(false);

/// Before anybody changes the title's program: whether it is the one the hold was made for.
///
/// # Safety
/// `base` is where the title's program is mapped; nothing of it runs yet.
pub unsafe fn verify(base: usize) {
    // SAFETY: the caller's.
    let same = unsafe { void_hold_verify(base) } == 1;
    if !same {
        tracing::warn!("VOID phone: this is not the program the sideways hold was made for; Project sideways is shown over the screen");
    }
    CHECKED.store(same, Release);
}

/// ... and after others did.
///
/// # Safety
/// As [`verify`].
pub unsafe fn install() {
    if CHECKED.load(Acquire) {
        // SAFETY: the caller's.
        let moments = unsafe { void_hold_install() };
        tracing::info!(moments, "VOID phone: the phone can be held sideways");
    }
}

/// A sideways program is open on the phone, or no longer: asked in every frame while an app is open.
pub fn want(on: bool) {
    // SAFETY: plain calls; the buffer is as long as is said.
    unsafe {
        void_hold_want(on.into());
        let mut line = [0u8; 200];
        loop {
            let n = void_hold_news(line.as_mut_ptr().cast(), line.len() as i32);
            if n <= 0 {
                break;
            }
            tracing::info!("VOID phone: {}", String::from_utf8_lossy(&line[..n as usize]));
        }
    }
}

/// The hold has something to do on the title's script thread.
#[inline]
pub fn due() -> bool {
    // SAFETY: a plain question.
    CHECKED.load(Relaxed) && unsafe { void_hold_due() } != 0
}

/// Does it.
///
/// # Safety
/// On the title's script thread, where a script may call the title's functions.
pub unsafe fn step() {
    // SAFETY: the caller's.
    unsafe { void_hold_step() }
}

/// Whether a sideways program goes on the phone: it is held sideways, or will be in a moment. Not where she can't hold it so.
pub fn takes_it() -> bool {
    // SAFETY: a plain question.
    unsafe { void_hold_state() >= 0 }
}

/// The wide picture as it lies on the phone, whose top points to the left: `wide` pixels a row, `high` rows.
pub fn turned(picture: &[[u8; 4]], wide: usize, high: usize) -> Vec<[u8; 4]> {
    (0..wide).flat_map(|x| (0..high).rev().map(move |y| picture[y * wide + x])).collect()
}
