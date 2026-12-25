//! App Maker's apps in the game's phone: menus of the player's own, and programs of this PC.
//!
//! The launcher writes the apps to a file (`VOID_APPS_PATH`); [`runtime`] looks at it four times a second, puts each app on the phone's home screen as
//! the game puts its own there, hears when one is chosen, and does what a menu's rows say. [`exe`] has the programs of this PC. What an app shows is a
//! picture ([`surface`]) that the renderer copies over the phone's own (`render/phone.rs`); while one is open it has the input ([`input`]).
//!
//! It is VOID's Classic engine's (`engine/apps/larp/src/void_phone.rs`, `engine/crates/larp-hle/src/phone_exe.rs`), for the same build of the game, so
//! all its places in the program are the same. What it hooks it takes last, behind mods ([`hook`]).
//!
//! Off with `VOID_APPS=0` or `VOID_PHONE_PROBE=0`, and without the launcher: that says with `VOID_PHONE_NATIVE_SURFACE`, `VOID_PHONE_NATIVE_CALLS` and
//! `VOID_PHONE_ICONS` what of it there is.
// (Taken over as they are.)
#[allow(clippy::all, dead_code)]
pub(crate) mod apps;
#[allow(clippy::all)]
mod catalog;
#[allow(clippy::all)]
mod exe;
pub(crate) mod hold;
pub(crate) mod hook;
pub(crate) mod input;
#[allow(clippy::all, dead_code, unused_unsafe)]
mod runtime;
pub(crate) mod surface;
pub(crate) mod target;

use std::sync::atomic::{AtomicBool, Ordering::*};

static THERE: AtomicBool = AtomicBool::new(false);
/// The engine's function for a script's target is what [`target`] counts on.
static TARGETS: AtomicBool = AtomicBool::new(false);

fn is(name: &str, value: &str) -> bool {
    std::env::var(name).is_ok_and(|v| v.trim() == value)
}

/// Before other people's libraries are given the program: whether it is what the apps count on.
///
/// # Safety
/// `base` is where the program of [`crate::title::BUILD`] is mapped; nothing of it runs yet.
pub(crate) unsafe fn verify(base: usize) {
    if is("VOID_APPS", "0") || is("VOID_PHONE_PROBE", "0") {
        tracing::info!("VOID phone: explicitly disabled");
        return;
    }
    // SAFETY: the caller's.
    let there = unsafe { runtime::verify(base) };
    // SAFETY: as above.
    TARGETS.store(there && unsafe { target::verify(base) }, Release);
    if there {
        // SAFETY: as above.
        unsafe { hold::verify(base) };
    }
    THERE.store(there, Release);
}

/// ... and after them.
///
/// # Safety
/// As [`verify`].
pub(crate) unsafe fn install(base: usize) {
    if THERE.load(Acquire) {
        // SAFETY: the caller's.
        unsafe {
            runtime::install(base);
            hold::install();
        }
        if TARGETS.load(Acquire) {
            // SAFETY: as above.
            unsafe { target::install(base) };
        }
    }
}

/// On the game's own thread, once in every tick of the game.
pub(crate) fn tick() {
    if THERE.load(Relaxed) {
        runtime::tick_commands();
    }
}
