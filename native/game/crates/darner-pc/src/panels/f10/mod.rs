//! VOID's settings menu over the game (F10): the one of 1.0.5, with its tabs, rows, texts and look.
//!
//! [`look`] is 1.0.5's own source (`engine/crates/larp-hle/src/settings/look.rs`), which the Classic engine still has, and [`menu`] what its `menu.rs`
//! does with keys and pads. What they ask of the engine around them is in [`engine`]. Keys are `controls.ini`'s (`darner_input::controls`), which both
//! engines and the launcher share.
//!
//! All of it happens on the panels' thread: it gives the menu what is held ([`input_with_keys`]) and paints what comes of it ([`painted`]).
mod engine;
pub(crate) use engine::SET_HERE;
mod extras;
#[allow(clippy::all, reason = "1.0.5's source as it is")]
#[rustfmt::skip]
mod look;
mod menu;
#[rustfmt::skip]
mod options;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

pub(crate) use look::{void_mouse_back as mouse_back, void_mouse_click as mouse_click, void_mouse_wheel as mouse_wheel};
pub(crate) use menu::{BACK, CONFIRM, DOWN, LEFT, NEXT_PAGE, PREV_PAGE, RESET, RESET_ALL, RIGHT, TOGGLE, UP, from_pad, input_with_keys};

use super::Pane;

struct State {
    /// The menu's own file: which console it is, and whether the menu is the narrow one.
    path: PathBuf,
    values: BTreeMap<String, String>,
    menu: menu::Menu,
    /// What the menu shows, while it is open, and how often that has changed.
    shown: Option<look::Shown>,
    changes: u64,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn state() -> MutexGuard<'static, Option<State>> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// VOID's version, as the launcher says it.
pub(crate) fn version() -> &'static str {
    static VERSION: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    VERSION.get_or_init(|| std::env::var("VOID_RELEASE_VERSION").unwrap_or_default())
}

/// Before the game begins: the menu for the settings in `settings` (`settings-native.ini`), and what of VOID's settings the engine reads only once.
pub(crate) fn load(settings: &Path) {
    let path = settings.with_file_name("menu-native.ini");
    let values = values_in(&darner_core::text::read(&path).unwrap_or_default());
    engine::begins(values.get("console").map(String::as_str));
    extras::begins();
    *state() = Some(State { path, values, menu: menu::Menu::default(), shown: None, changes: 0 });
}

fn values_in(text: &str) -> BTreeMap<String, String> {
    let line = |line: &str| {
        let (key, value) = line.split([';', '#']).next()?.split_once('=')?;
        Some((key.trim().to_owned(), value.trim().to_owned())).filter(|(key, value)| !key.is_empty() && !value.is_empty())
    };
    text.trim_start_matches('\u{FEFF}').lines().filter_map(line).collect()
}

/// How often what the menu shows has changed: it is painted again with every change.
pub(crate) fn changes() -> u64 {
    state().as_ref().map_or(0, |s| s.changes)
}

/// The menu over a picture of this size, while it is open.
pub(crate) fn painted([width, height]: [u32; 2]) -> Option<Pane> {
    // (Painting takes a while, and the window's thread may click meanwhile.)
    let shown = state().as_ref()?.shown.clone()?;
    let (width, height, texels) = shown.paint(width, height)?;
    Some(super::cut_out([width, height], &texels))
}

#[cfg(test)]
mod tests;
