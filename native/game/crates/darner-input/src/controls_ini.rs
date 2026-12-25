//! VOID's `controls.ini` as a file: where it is, and the lines in it that are no key of F10's ([`crate::controls`] has those): vibration, how hard keys
//! press the triggers, a pad's own buttons, the key for a screenshot.
use std::collections::HashMap;
use std::path::PathBuf;

use darner_core::text::read as text_of;

use super::mnk::key;

/// The file the launcher names, whether it is there or not; else the one with the settings.
pub(crate) fn path() -> Option<PathBuf> {
    let named = std::env::var_os("DARNER_CONTROLS_INI").filter(|path| !path.is_empty()).map(PathBuf::from);
    named.or_else(|| std::env::var_os("DARNER_DATA_DIR").map(|data| PathBuf::from(data).join("7952987A").join("controls.ini")))
}

fn file() -> Option<(PathBuf, String)> {
    path().and_then(|path| text_of(&path).ok().map(|text| (path, text)))
}

fn lines(text: &str) -> HashMap<String, String> {
    let line = |line: &str| {
        let (name, value) = line.split([';', '#']).next()?.split_once('=')?;
        let (name, value) = (name.trim(), value.trim());
        (!name.is_empty() && !name.starts_with('[') && !value.is_empty()).then(|| (name.to_ascii_lowercase(), value.to_owned()))
    };
    text.trim_start_matches('\u{FEFF}').lines().filter_map(line).collect()
}

/// What the file says, by the names of its lines in small letters; nothing without the file.
pub(crate) fn all() -> HashMap<String, String> {
    file().map_or_else(HashMap::new, |(_, text)| lines(&text))
}

/// One line of the file, by its name in small letters.
pub fn kept(name: &str) -> Option<String> {
    all().remove(name)
}

/// The keys for a screenshot: F12 without a line. (Read once.)
pub fn screenshot_keys() -> Vec<u8> {
    static KEYS: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    KEYS.get_or_init(|| screenshot_in(&file().map(|(_, text)| text).unwrap_or_default())).clone()
}

fn screenshot_in(text: &str) -> Vec<u8> {
    const F12: u8 = 0x7b;
    let said = lines(text);
    let Some(value) = said.get("screenshot").or_else(|| said.get("screen_shot")) else { return vec![F12] };
    if matches!(value.to_ascii_lowercase().as_str(), "none" | "unbound") {
        return Vec::new();
    }
    let known: Vec<u8> = value.split(',').filter_map(key).collect();
    if known.is_empty() { vec![F12] } else { known }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_for_a_screenshot() {
        assert_eq!(screenshot_in(""), [0x7b]);
        assert_eq!(screenshot_in("screenshot = F9, Num5"), [0x78, 0x65]);
        assert!(screenshot_in("screenshot = none").is_empty());
        assert_eq!(screenshot_in("screenshot = nonsense"), [0x7b]);
    }
}
