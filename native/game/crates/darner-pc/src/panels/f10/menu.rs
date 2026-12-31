//! What F10's menu does with the keys and pads that are held: 1.0.5's `menu.rs`, without the classic panel it no longer showed.
use std::time::{Duration, Instant};

use darner_input::{controls, mnk, pad_map};

use super::{State, look, state};

/// The menu's actions, as bits of what is held.
pub(crate) const UP: u32 = 1;
pub(crate) const DOWN: u32 = 2;
pub(crate) const LEFT: u32 = 4;
pub(crate) const RIGHT: u32 = 8;
pub(crate) const CONFIRM: u32 = 0x10;
pub(crate) const BACK: u32 = 0x20;
pub(crate) const PREV_PAGE: u32 = 0x40;
pub(crate) const NEXT_PAGE: u32 = 0x80;
pub(crate) const TOGGLE: u32 = 0x100;
/// The row picked back to its default (X on a pad, Space).
pub(crate) const RESET: u32 = 0x400;
/// Every option of the tab back to its default, asked first (Y on a pad, F).
pub(crate) const RESET_ALL: u32 = 0x800;

const DIRECTIONS: u32 = UP | DOWN | LEFT | RIGHT;
/// A direction held repeats after this, then this often.
const REPEAT_AFTER: Duration = Duration::from_millis(350);
const REPEAT_EVERY: Duration = Duration::from_millis(90);
/// Without a new picture for this long the game stands still.
const STANDS: Duration = Duration::from_millis(150);

const F10: u8 = 0x79;
const ESCAPE: u8 = 0x1b;
const DELETE: u8 = 0x2e;

#[derive(Clone, Copy, Debug)]
struct Rebind {
    control: usize,
    /// Wait for the Enter/A press that started rebinding to be released first.
    wait_release: bool,
}

#[derive(Default)]
pub(super) struct Menu {
    pub(super) open: bool,
    /// While waiting for the user to press a key to rebind.
    rebind: Option<Rebind>,
    /// Ignore navigation keys until all keys are released after a rebind finishes.
    rebind_swallow: bool,
    /// What was held at the last poll.
    held: u32,
    /// The direction repeating and when it repeats next.
    repeat: Option<(u32, Instant)>,
    /// How many pictures the window had shown when there was a new one last, and when that was.
    picture: Option<(u64, Instant)>,
    /// Closed, and the game gets nothing until all is let go.
    swallow: bool,
    /// The controller's button that waited for another at the last poll.
    pad_target: Option<usize>,
    /// A line for the next picture (a confirmation or refused change).
    pub(super) note: Option<String>,
    /// Where the cursor is.
    pub(super) look: look::Place,
}

/// Whether the last press came from a pad (its buttons are shown then).
pub(crate) fn from_pad(pad: bool) {
    if let Some(s) = state().as_mut() {
        s.menu.look.pad = pad;
    }
}

/// A value of the menu's own file.
pub(super) fn value(s: &State, key: &str) -> Option<String> {
    s.values.get(key).cloned()
}

/// A value of the menu's own file set and the file written.
pub(super) fn set_value(s: &mut State, key: &str, to: &str) {
    s.values.insert(key.to_owned(), to.to_owned());
    let text: String = s.values.iter().map(|(k, v)| format!("{k} = {v}\n")).collect();
    if let Err(e) = mnk::save_atomic(&s.path, &text) {
        tracing::warn!("menu: {} is not written: {e}", s.path.display());
    }
}

/// The direction that repeats now, if one does. While the game stands still (some settings have it make all its pictures anew, which takes most of a
/// second) nothing repeats, and what is held then has to be held on afterwards: whoever pressed once has not seen yet that it was heard.
fn again(repeat: &mut Option<(u32, Instant)>, pressed: u32, held: u32, stands: bool, now: Instant) -> u32 {
    match *repeat {
        _ if pressed & DIRECTIONS != 0 => {
            let d = pressed & DIRECTIONS;
            *repeat = Some((d & d.wrapping_neg(), now + REPEAT_AFTER));
        }
        Some((d, _)) if held & d == 0 => *repeat = None,
        Some((d, _)) if stands => *repeat = Some((d, now + REPEAT_AFTER)),
        Some((d, at)) if now >= at => {
            *repeat = Some((d, now + REPEAT_EVERY));
            return d;
        }
        _ => {}
    }
    0
}

/// The menu's share of a look at the input: `held` actions, `anything` pressed, and the keys that are held, for a new binding. True: the game gets
/// nothing of it.
pub(crate) fn input_with_keys(held: u32, anything: bool, keys: &[u8]) -> bool {
    let mut guard = state();
    let Some(s) = guard.as_mut() else { return false };
    // (A controller's button that was waited for has come, or nobody waits any more.)
    let target = Some(pad_map::target()).filter(|&target| target < pad_map::PLACES);
    if std::mem::replace(&mut s.menu.pad_target, target) != target && s.menu.open {
        look::show(s);
    }
    if s.menu.open && s.menu.rebind.is_some() {
        rebind(s, held, keys);
        return true;
    }
    if s.menu.open && s.menu.rebind_swallow {
        s.menu.rebind_swallow = anything;
        s.menu.held = if anything { held } else { 0 };
        return true;
    }
    let pressed = held & !s.menu.held;
    s.menu.held = held;
    if pressed & TOGGLE != 0 {
        if s.menu.open {
            close(s);
        } else {
            s.menu.open = true;
            s.menu.swallow = false;
            look::show(s);
        }
        return true;
    }
    if !s.menu.open {
        s.menu.swallow &= anything;
        return s.menu.swallow;
    }
    let now = Instant::now();
    let shown = crate::render::frames::shown_so_far();
    let last = match s.menu.picture {
        Some((n, last)) if n == shown => last,
        _ => now,
    };
    s.menu.picture = Some((shown, last));
    let act = pressed | again(&mut s.menu.repeat, pressed, held, now.saturating_duration_since(last) > STANDS, now);
    let new = if act != 0 {
        look::act_on(s, act);
        true
    } else {
        look::take_mouse_action(s)
    };
    if new && s.menu.open {
        look::show(s);
    }
    true
}

/// The next key or button of the mouse is the one for the control that is picked.
fn rebind(s: &mut State, held: u32, keys: &[u8]) {
    let Some(of) = s.menu.rebind.as_mut() else { return };
    s.menu.held = held;
    if of.wait_release {
        let _ = mnk::take_rebind_mouse_vk();
        of.wait_release = held & CONFIRM != 0 || !keys.is_empty();
        return;
    }
    // Prefer a side/middle mouse button click or non-modifier keyboard key if multiple keys are held at once, while still allowing standalone
    // Shift / Ctrl / Alt bindings.
    let is_modifier = |vk: u8| matches!(vk, 0x10..=0x12 | 0xA0..=0xA5);
    let all = || keys.iter().copied().filter(|&vk| vk != F10);
    let Some(vk) = mnk::take_rebind_mouse_vk().or_else(|| all().find(|&vk| !is_modifier(vk))).or_else(|| all().next()) else { return };
    let meta = controls::CONTROLS[of.control];
    s.menu.rebind = None;
    mnk::set_capturing_rebind(false);
    s.menu.rebind_swallow = true;
    let name = |path: std::path::PathBuf| path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    s.menu.note = Some(match vk {
        ESCAPE => "Rebind cancelled.".to_owned(),
        DELETE => match controls::clear_control(meta.key) {
            Ok(path) => format!("Cleared {} (saved to {}).", meta.label, name(path)),
            Err(e) => format!("Cleared {} (save failed: {e}).", meta.label),
        },
        vk => match controls::rebind_control(meta.key, vk) {
            Ok((key, path)) => format!("Bound {} -> {key} (saved to {}).", meta.label, name(path)),
            Err(e) => format!("Bound {} live, but could not save controls.ini ({e}).", meta.label),
        },
    });
    look::show(s);
}

pub(super) fn void_begin_rebind(s: &mut State, control: usize) {
    if control >= controls::CONTROLS.len() {
        return;
    }
    mnk::set_capturing_rebind(true);
    s.menu.rebind = Some(Rebind { control, wait_release: true });
    s.menu.note = Some("Press a key or Mouse3/4/5. Esc cancels; Delete clears.".into());
}

pub(super) fn close(s: &mut State) {
    look::close_mouse(s);
    s.menu.open = false;
    s.menu.look.choosing = None;
    s.menu.rebind = None;
    s.menu.rebind_swallow = false;
    mnk::set_capturing_rebind(false);
    s.menu.repeat = None;
    s.menu.note = None;
    s.menu.swallow = true;
    s.shown = None;
    s.changes += 1;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_is_one_step_however_long_the_game_stands_still() {
        let start = Instant::now();
        // Looked at every 10 ms: `held` until then, and the game stands still between two moments (as noticed). How many steps come of it.
        let steps = |until: u64, still: std::ops::Range<u64>| {
            let mut repeat = None;
            let step = |ms: u64| {
                let held = if ms < until { RIGHT } else { 0 };
                let pressed = if ms == 0 { RIGHT } else { 0 };
                (pressed | again(&mut repeat, pressed, held, still.contains(&ms), start + Duration::from_millis(ms))) & RIGHT != 0
            };
            (0..300).map(|n| n * 10).map(step).filter(|&there| there).count()
        };
        assert_eq!(steps(100, 0..0), 1);
        // Held on: after 350 ms, then every 90.
        assert_eq!(steps(630, 0..0), 5);
        // It is let go only when the game goes on after 0.9 s, or a little later.
        assert_eq!((steps(920, 170..900), steps(1200, 170..900)), (1, 1));
        // Held on beyond that it repeats.
        assert!(steps(1500, 170..900) > 1);
    }
}
