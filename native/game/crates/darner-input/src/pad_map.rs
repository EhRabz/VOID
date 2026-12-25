//! Which button of a pad presses which of the game's (F10 -> Controls -> Controller), as 1.0.5 has it: sixteen places, the fourteen buttons in the
//! order of their bits and then both triggers. The file, named by `VOID_PAD_MAP`, has for each the place it stands for; Classic reads the same one.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use crate::pad::PadState;

pub const PLACES: usize = 16;
const BUTTONS: u32 = 0x3fff;

static MAP: OnceLock<Mutex<[usize; PLACES]>> = OnceLock::new();
/// The place that waits for a button; [`PLACES`]: none does.
static TARGET: AtomicUsize = AtomicUsize::new(PLACES);
static RELEASED: AtomicBool = AtomicBool::new(false);

fn file() -> Option<PathBuf> {
    std::env::var_os("VOID_PAD_MAP").filter(|path| !path.is_empty()).map(PathBuf::from)
}

fn parse(text: &str) -> [usize; PLACES] {
    let mut map = std::array::from_fn(|i| i);
    let said: Vec<_> = text.split_whitespace().filter_map(|n| n.parse::<usize>().ok()).collect();
    if matches!(said.len(), 14 | PLACES) && said.iter().all(|&to| to < said.len()) {
        map[..said.len()].copy_from_slice(&said);
    }
    map
}

fn lock() -> MutexGuard<'static, [usize; PLACES]> {
    let map = MAP.get_or_init(|| Mutex::new(parse(&file().and_then(|path| std::fs::read_to_string(path).ok()).unwrap_or_default())));
    map.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn map() -> [usize; PLACES] {
    *lock()
}

/// The next button pressed is the one for `target`.
pub fn capture(target: usize) {
    RELEASED.store(false, Relaxed);
    TARGET.store(target, Relaxed);
}

pub fn target() -> usize {
    TARGET.load(Relaxed)
}

/// The places that are pressed, a bit each.
fn pressed(pad: &PadState) -> u32 {
    pad.buttons & BUTTONS | u32::from(pad.left_trigger > 0.5) << 14 | u32::from(pad.right_trigger > 0.5) << 15
}

/// While a place waits for its button the pad is its own (true). `cancel`: nobody wants that any more.
pub fn listen(pad: &PadState, cancel: bool) -> bool {
    let target = target();
    if target >= PLACES {
        return false;
    }
    if cancel {
        capture(PLACES);
        return false;
    }
    let raw = pressed(pad);
    if raw == 0 {
        RELEASED.store(true, Relaxed);
        return true;
    }
    if !RELEASED.load(Relaxed) || raw.count_ones() != 1 {
        return true;
    }
    let mut map = lock();
    let next = with(*map, raw.trailing_zeros() as usize, target);
    match file().map(|path| save(&path, &next)) {
        Some(Err(e)) => tracing::warn!("VOID's controller bindings could not be saved: {e}"),
        _ => *map = next,
    }
    capture(PLACES);
    true
}

/// `source` stands for `target`; what did so before gets what `source` had.
fn with(mut map: [usize; PLACES], source: usize, target: usize) -> [usize; PLACES] {
    let old = map[source];
    if let Some(other) = map.iter().position(|&to| to == target) {
        map[other] = old;
    }
    map[source] = target;
    map
}

fn save(path: &Path, map: &[usize; PLACES]) -> std::io::Result<()> {
    std::fs::write(path, map.map(|n| n.to_string()).join(" "))
}

/// The pad as the game gets it.
pub fn over(pad: PadState) -> PadState {
    changed(&map(), pad)
}

fn changed(map: &[usize; PLACES], pad: PadState) -> PadState {
    let triggers = [pad.left_trigger, pad.right_trigger];
    let mut new = PadState { buttons: pad.buttons & !BUTTONS, left_trigger: 0.0, right_trigger: 0.0, ..pad };
    for (i, &to) in map.iter().enumerate() {
        let value = if i < 14 { f32::from(u8::from(pad.buttons & 1 << i != 0)) } else { triggers[i - 14] };
        match to {
            14 => new.left_trigger = new.left_trigger.max(value),
            15 => new.right_trigger = new.right_trigger.max(value),
            _ if value > 0.5 => new.buttons |= 1 << to,
            _ => {}
        }
    }
    new
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pad::{A, B};

    #[test]
    fn two_buttons_change_places() {
        let usual = parse("");
        assert_eq!((usual[0], usual[15], parse("3 4")), (0, 15, usual));
        // A (place 2) for the right trigger: the trigger is A then.
        let map = with(usual, 2, 15);
        assert_eq!((map[2], map[15]), (15, 2));
        let pad = PadState { buttons: A | B | 0x4000_0000, right_trigger: 0.9, left_trigger: 0.3, left_x: 0.5, ..PadState::REST };
        let new = changed(&map, pad);
        assert_eq!((new.buttons, new.right_trigger, new.left_trigger, new.left_x), (A | B | 0x4000_0000, 1.0, 0.3, 0.5));
        assert_eq!(changed(&usual, pad), pad);
    }

    #[test]
    fn the_file_is_the_one_classic_reads() {
        let mut map = parse("");
        map.swap(0, 1);
        let path = std::env::temp_dir().join(format!("void-pad-map-{}", std::process::id()));
        save(&path, &map).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!((text.as_str(), parse(&text)), ("1 0 2 3 4 5 6 7 8 9 10 11 12 13 14 15", map));
        assert_eq!(parse("1 0 2 3 4 5 6 7 8 9 10 11 12 13")[..3], [1, 0, 2]);
    }
}
