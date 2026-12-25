//! What F10's menu asks of the native engine: which of VOID's settings it has, what they are now, and to change them.
//!
//! VOID's settings are lines of the launcher's file (`VOID_LAUNCH_INI`). Those the native engine has too ([`SHARED`]) are options of `crate::settings`
//! besides, and what counts is those; the menu writes both, so that the launcher and the Classic engine show the same. The rest is how the Classic
//! engine translates the console's graphics: the native one has nothing it could change, so the menu keeps it for Classic and says so.
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::OnceLock;

use crate::render::{generate, reflex};
use crate::settings;

/// VOID's setting, the engine's option, and how a value that has another name is called there.
const SHARED: &[(&str, &str, &[(&str, &str)])] = &[
    ("LARP_RESOLUTION", "resolution", &[]),
    ("LARP_DISPLAY_MODE", "display_mode", &[]),
    ("LARP_FRAME_RATE", "frame_rate", &[]),
    ("LARP_SKIP_INTRO", "skip_intro", &[("0", "off"), ("1", "on"), ("1", "all")]),
    ("LARP_UPSCALER", "upscaler", &[]),
    ("LARP_UPSCALER_SCALE", "upscaler_mode", &[]),
    ("LARP_DLSS_PRESET", "dlss_preset", &[("J", "j"), ("K", "k"), ("L", "l"), ("M", "m")]),
    ("LARP_FRAME_GENERATOR", "frame_generator", &[]),
    ("LARP_FRAME_GENERATION", "frame_generation", &[]),
    ("LARP_REFLEX", "reflex", &[]),
];
const WORKERS: &str = "LARP_SUBRENDER_WORKERS";
const WORKERS_HERE: &str = "DARNER_SUBRENDER_WORKERS";
/// As many as there can be. The engine takes as many as the processor is good for by itself, so nothing is said for that.
const MOST_WORKERS: &str = "8";
const CONSOLE: &str = "DARNER_CONSOLE";

/// When a change of a setting counts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum When {
    Live,
    Restart,
    /// Only in the Classic engine.
    Classic,
}

pub(super) fn when(key: &str) -> When {
    match key {
        "profile" | "LARP_RESOLUTION" | "LARP_SKIP_INTRO" | "LARP_MFG_UNLOCKER" | WORKERS => When::Restart,
        _ if option(key).is_some() => When::Live,
        _ => When::Classic,
    }
}

fn option(key: &str) -> Option<&'static (&'static str, &'static str, &'static [(&'static str, &'static str)])> {
    SHARED.iter().find(|(ours, ..)| *ours == key)
}

fn there<'a>(names: &[(&str, &'a str)], value: &'a str) -> &'a str {
    names.iter().find(|(ours, _)| *ours == value).map_or(value, |(_, theirs)| theirs)
}

fn here(names: &[(&str, &str)], value: &str) -> String {
    names.iter().find(|(_, theirs)| *theirs == value).map_or(value, |(ours, _)| ours).to_owned()
}

/// The launcher's file.
pub(super) fn file() -> Option<PathBuf> {
    std::env::var_os("VOID_LAUNCH_INI").filter(|path| !path.is_empty()).map(PathBuf::from)
}

pub(super) fn lines(text: &str) -> BTreeMap<String, String> {
    text.lines().filter_map(|line| line.split_once('=')).map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned())).collect()
}

/// VOID's settings as this run began with them.
static BEGAN: OnceLock<BTreeMap<String, String>> = OnceLock::new();

/// Before the game begins. `console`: which one the menu's file says it is.
pub(super) fn begins(console: Option<&str>) {
    let mut began = file().and_then(|path| std::fs::read_to_string(path).ok()).map(|text| lines(&text)).unwrap_or_default();
    let give = |variable: &str, value: &str| {
        if std::env::var_os(variable).is_none_or(|said| said.is_empty()) {
            tracing::info!("menu: {variable}={value}");
            // SAFETY: Windows has a lock of its own for these.
            unsafe { std::env::set_var(variable, value) };
        }
    };
    if let Some(console) = console {
        give(CONSOLE, console);
    }
    if let Some(workers) = began.get(WORKERS).filter(|n| matches!(n.as_str(), "5" | "6" | "7")) {
        give(WORKERS_HERE, workers);
    }
    // (Without pads they stay on, or nothing would be left to play with.)
    let off = darner_input::kept_in_controls_ini("enabled").is_some_and(|on| matches!(on.trim(), "0" | "off" | "false"));
    if off && std::env::var("DARNER_NO_PADS").as_deref() != Ok("1") {
        give("DARNER_MNK", "0");
    }
    // What the engine takes over only once.
    for key in ["LARP_RESOLUTION", "LARP_SKIP_INTRO"] {
        if let Some(value) = chosen(key) {
            began.insert(key.to_owned(), value);
        }
    }
    let _ = BEGAN.set(began);
}

/// Variables that [`begins`] sets: a new start of the program is to read the files again.
pub(crate) const SET_HERE: [&str; 3] = [CONSOLE, WORKERS_HERE, "DARNER_MNK"];

/// What the player has chosen for a setting that the engine has too.
pub(super) fn chosen(key: &str) -> Option<String> {
    let (_, theirs, names) = option(key)?;
    let o = settings::shown().into_iter().find(|o| o.def.key == *theirs)?;
    let text = o.fixed.map(|(value, _)| value).or_else(|| o.pick.map(|i| o.def.choices[i].text.to_owned()))?;
    Some(here(names, &text))
}

/// What counts now; none: what the setting is by itself.
pub(super) fn running(key: &str) -> Option<String> {
    let began = || BEGAN.get().and_then(|began| began.get(key).cloned());
    match key {
        "profile" => {
            let small = std::env::var(CONSOLE).is_ok_and(|which| which.trim().eq_ignore_ascii_case("series-s"));
            Some(if small { "series-s" } else { "series-x" }.to_owned())
        }
        WORKERS => Some(std::env::var(WORKERS_HERE).ok().filter(|n| !n.is_empty()).unwrap_or_else(|| MOST_WORKERS.to_owned())),
        "LARP_FRAME_GENERATION" => Some(match generated() {
            0 => "off".to_owned(),
            n => format!("{}x", n + 1),
        }),
        "LARP_FRAME_GENERATOR" => generator().map(str::to_owned).or_else(|| chosen(key)),
        _ if when(key) == When::Live => chosen(key),
        _ => began().filter(|value| !value.is_empty()),
    }
}

/// How many pictures are made to each of the engine's frames.
pub(super) fn generated() -> u32 {
    generate::made()
}

/// Who makes them, while any are made.
pub(super) fn generator() -> Option<&'static str> {
    generate::making().map(|(_, who)| match who {
        "DLSS" => "dlss",
        "FSR" => "fsr",
        _ => "mvfg",
    })
}

pub(super) fn generation() -> String {
    generate::status()
}

/// What the driver does with Reflex now.
pub(super) fn latency() -> String {
    match reflex::now() {
        0 => "Reflex is not active in the driver now.",
        1 => "Reflex is active in the driver.",
        _ => "Reflex is active in the driver, with Boost.",
    }
    .to_owned()
}

/// Gives a setting one of its values, as far as the engine has it: at once, or from the next start. What the engine cannot do is an error.
pub(super) fn choose(key: &str, value: &str) -> Result<(), String> {
    let Some((_, theirs, names)) = option(key) else { return Ok(()) };
    if matches!(value, "dittosr" | "ditto") {
        return Err("DittoSR runs on the Classic engine only. Choose the engine in the VOID launcher.".into());
    }
    // (There the number of pictures says that there are none.)
    let (theirs, value) = if key == "LARP_FRAME_GENERATOR" && value == "off" { ("frame_generation", "off") } else { (*theirs, there(names, value)) };
    settings::choose(theirs, settings::named(theirs, value)?)
}

#[cfg(test)]
mod tests {
    use super::super::look;
    use super::*;

    #[test]
    fn every_shared_setting_has_the_menus_values() {
        for (key, theirs, names) in SHARED {
            for &value in look::choices(key) {
                if matches!(value, "dittosr" | "ditto") || (*key, value) == ("LARP_FRAME_GENERATOR", "off") {
                    continue;
                }
                let name = there(names, value);
                assert!(settings::named(theirs, name).is_ok_and(|pick| pick.is_some()), "{key}: {value}");
                assert_eq!(here(names, name), value);
            }
        }
        assert!(choose("LARP_UPSCALER", "dittosr").is_err());
        assert!(choose("LARP_HEAP_AHEAD", "1").is_ok());
        assert_eq!((when("LARP_REFLEX"), when("LARP_RESOLUTION"), when("LARP_HEAP_AHEAD")), (When::Live, When::Restart, When::Classic));
    }
}
