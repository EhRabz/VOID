//! Settings the engine reads only while it starts, or not at all, made to count at once.
//!
//! - Its keeper of the settings compares old and new ones. For some fields it then has the renderer make everything again that comes from the settings
//!   (the frame reset). Other fields are read by the same makers, but a change of them asks for no reset, so that they counted from the next start only.
//!   Here a reset is asked for with those too ([`ask_reset`]). The quality of reflections needs it most: how large the reflections' textures are is
//!   another number at once, and the textures stay as they were until the reset. Changing it during play is said to have crashed without one.
//! - The quality of the time of day is kept in a number of its own besides, which only the start writes ([`set_time_of_day`]).
//! - So are how many vehicles are shown in high detail ([`set_detailed_vehicles`]) and the texture limit of what people carry ([`set_props_limit`]).
//! - How far grass is drawn is a scale the engine works out for every frame, next to those of everything else. The field meant for it goes nowhere: here
//!   it is multiplied in ([`set_grass`]). Grass is a kind of entity of its own there, and nothing else takes this scale.
//! - Whether passes ask for coarser shading is a flag that only the start raises ([`crate::render::rates`]).
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicUsize, Ordering::*};

use darner_loader::{DetourError, call_site, detour};

static BASE: AtomicUsize = AtomicUsize::new(0);

// ---- The frame reset ----------------------------------------------------------------------------------------------------------------------

/// `frame_settings_needs_restart_cmp(manager, out, settings) -> out`: whether a changed field needs the reset (`push rsi; sub rsp, 20h`).
const COMPARES: (usize, [u8; 5]) = (0x0224_29A0, [0x56, 0x48, 0x83, 0xEC, 0x20]);
static COMPARE: AtomicUsize = AtomicUsize::new(0);
static RESET: AtomicBool = AtomicBool::new(false);

/// The next change that is handed to the engine's keeper has the frame reset (`true`), or only if the engine wants it.
pub(crate) fn ask_reset(wanted: bool) {
    RESET.store(wanted, Release);
}

extern "system" fn compare(manager: usize, out: *mut u8, settings: usize) -> *mut u8 {
    // SAFETY: the function whose place this took, with its own arguments; `out` is the caller's byte.
    unsafe {
        let said = std::mem::transmute::<usize, extern "system" fn(usize, *mut u8, usize) -> *mut u8>(COMPARE.load(Acquire))(manager, out, settings);
        if RESET.swap(false, AcqRel) {
            *out |= 1;
        }
        said
    }
}

// ---- The time of day ----------------------------------------------------------------------------------------------------------------------

const TIME_OF_DAY: usize = 0x0AB4_BE1C;

/// The number the makers read, as the start would write it from the field.
pub(crate) fn set_time_of_day(quality: u32) {
    let base = BASE.load(Acquire);
    if base != 0 {
        // SAFETY: a number of the program's own; whoever reads it reads the old or the new one.
        unsafe { AtomicU32::from_ptr((base + TIME_OF_DAY) as *mut u32) }.store(quality, Release);
    }
}

// ---- Vehicles in high detail, and what people carry ----------------------------------------------------------------------------------------

/// What the vehicles' start keeps of the settings, and the keeper of the detailed models, which looks at its number with every update.
const VEHICLES_KEPT: usize = 0x0908_F6EC;
const VEHICLES_AT_ONCE: usize = 0x08FE_6C30;
/// Whether vehicles do without their most detailed model altogether.
const VEHICLES_PLAIN: usize = 0x092E_13A0;
/// `fn() -> u32`: not zero where the engine lets the number be none.
const NONE_ALLOWED: usize = 0x0577_AFA0;
/// Looked at with every request for the model of such a thing: what is there already stays as it is.
const PROPS_LIMIT: usize = 0x0789_55C8;

/// The number as the vehicles' start makes it of the field: at least one, unless none is allowed.
fn at_once(field: u32, none_allowed: bool) -> u32 {
    if field == 0 && !none_allowed { 1 } else { field }
}

/// How many vehicles are in high detail at once, as the start would write it.
pub(crate) fn set_detailed_vehicles(field: u32) {
    let base = BASE.load(Acquire);
    if base != 0 {
        // SAFETY: the engine's function, which takes nothing and answers from a number of its own; and numbers of the program's own: whoever reads
        // them reads the old or the new one.
        unsafe {
            let none_allowed = std::mem::transmute::<usize, extern "system" fn() -> u32>(base + NONE_ALLOWED)() != 0;
            let count = at_once(field, none_allowed);
            for (at, v) in [(VEHICLES_KEPT, count), (VEHICLES_AT_ONCE, count), (VEHICLES_PLAIN, u32::from(count.cast_signed() <= 0))] {
                AtomicU32::from_ptr((base + at) as *mut u32).store(v, Release);
            }
        }
    }
}

/// The highest texture quality of what people wear and carry.
pub(crate) fn set_props_limit(limit: u8) {
    let base = BASE.load(Acquire);
    if base != 0 {
        // SAFETY: a byte of the program's own; whoever reads it reads the old or the new one.
        unsafe { AtomicU8::from_ptr((base + PROPS_LIMIT) as *mut u8) }.store(limit, Release);
    }
}

// ---- Grass --------------------------------------------------------------------------------------------------------------------------------

/// The call that works out this frame's scales, and the one for grass among them.
const SCALES: (usize, [u8; 5]) = (0x0080_D263, [0xE8, 0x88, 0x9F, 0x64, 0x03]);
const SCALES_OF: usize = 0x03E5_71F0;
const GRASS_SCALE: usize = 0x0A15_E080 + 0x90;
static WORKS_OUT: AtomicUsize = AtomicUsize::new(0);
/// How many times the engine's own distance (the bits of it).
static GRASS: AtomicU32 = AtomicU32::new(1f32.to_bits());

/// Whether passes ask for coarser shading.
const COARSER: usize = 0x0877_0388;

pub(crate) fn set_grass(times: f32) {
    let times = if times.is_finite() { times.clamp(0.05, 8.0) } else { 1.0 };
    GRASS.store(times.to_bits(), Relaxed);
}

/// A scale of the engine's with the player's in it.
fn scaled(engines: f32, times: f32) -> f32 {
    if engines.is_finite() && engines > 0.0 { engines * times } else { engines }
}

extern "system" fn scales() {
    // SAFETY: the function whose place this took: it has no arguments and answers nothing. It writes the scale anew every time, on this thread; the
    // others get it from there later.
    unsafe {
        std::mem::transmute::<usize, extern "system" fn()>(WORKS_OUT.load(Acquire))();
        let base = BASE.load(Acquire);
        let times = f32::from_bits(GRASS.load(Relaxed));
        if times != 1.0 {
            let at = (base + GRASS_SCALE) as *mut f32;
            at.write(scaled(at.read(), times));
        }
        // (Never lowered again: the renderer leaves the asked rate alone when the player does not want it.)
        if crate::render::rates::wanted() {
            AtomicBool::from_ptr((base + COARSER) as *mut bool).store(true, Relaxed);
        }
    }
}

// ---- The places ---------------------------------------------------------------------------------------------------------------------------

/// # Safety
/// See [`super::install`].
pub(super) unsafe fn install(base: usize) {
    BASE.store(base, Release);
    WORKS_OUT.store(base + SCALES_OF, Release);
    // SAFETY: by contract; the bytes are compared, and ours take and give what the engine's do.
    let placed: [(&str, Result<(), DetourError>); 2] = unsafe {
        [
            ("settings that need the frame reset", detour(base + COMPARES.0, &COMPARES.1, &[], compare as *const () as usize, &COMPARE)),
            ("how far grass is drawn", call_site(base + SCALES.0, &SCALES.1, scales as *const () as usize)),
        ]
    };
    for (what, done) in placed {
        match done {
            Ok(()) => tracing::info!("the engine: {what}: a change counts at once"),
            Err(why) => tracing::warn!("the engine: {what}: as the engine has it: {why}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_call_is_that_of_the_scales() {
        let [_, a, b, c, d] = SCALES.1;
        assert_eq!((SCALES.0 + 5).wrapping_add_signed(i32::from_le_bytes([a, b, c, d]) as isize), SCALES_OF);
    }

    #[test]
    fn no_vehicle_in_detail_only_where_the_engine_allows_it() {
        assert_eq!([at_once(0, false), at_once(0, true), at_once(1, false), at_once(8, true)], [1, 0, 1, 8]);
    }

    #[test]
    fn a_reset_is_asked_for_once() {
        extern "system" fn engines(_: usize, out: *mut u8, _: usize) -> *mut u8 {
            // SAFETY: this test's own byte.
            unsafe { out.write(0) };
            out
        }
        COMPARE.store(engines as *const () as usize, Release);
        let mut out = 7u8;
        ask_reset(true);
        assert_eq!(compare(0, &mut out, 0), &raw mut out);
        assert_eq!(out, 1);
        compare(0, &mut out, 0);
        assert_eq!(out, 0);
    }

    #[test]
    fn grass_is_scaled_only_by_what_makes_sense() {
        assert_eq!((scaled(2.0, 0.5), scaled(0.0, 0.5), scaled(-1.0, 2.0)), (1.0, 0.0, -1.0));
        set_grass(f32::NAN);
        assert_eq!(f32::from_bits(GRASS.load(Relaxed)), 1.0);
        set_grass(100.0);
        assert_eq!(f32::from_bits(GRASS.load(Relaxed)), 8.0);
        set_grass(1.0);
    }
}
