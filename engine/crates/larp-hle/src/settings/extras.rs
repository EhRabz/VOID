//! What F10's menu asks of the Classic engine for the game's own options
//! (`super::options`). Those this engine has are options of its settings;
//! the others are the Native engine's and are kept in its own file, beside
//! this one's. The launcher's Settings read and write them there too.

use super::options::EXTRA;
use super::{Opt, SETTINGS, State, When, menu};

/// Behind an option's text, and beside it, where only the other engine has it.
pub(super) const ELSEWHERE: &str = "Native engine";
pub(super) const NOT_HERE: &str = "NATIVE ENGINE\tThe Classic engine does not have this, so it changes nothing in this session. It is saved for the Native engine.";
pub(super) const SAVED_ELSEWHERE: &str = "Saved for the Native engine. Classic does not have this.";
const NATIVE: &str = "settings-native.ini";

fn place(k: usize) -> Option<usize> {
    let key = EXTRA[k].classic;
    SETTINGS.iter().position(|def| !key.is_empty() && def.key == key)
}

fn or_first(k: usize, chosen: Option<String>) -> String {
    let field = &EXTRA[k].field;
    chosen
        .filter(|v| v != "default")
        .unwrap_or_else(|| field.choices[field.default].to_owned())
}

fn entry(line: &str) -> Option<(&str, &str)> {
    let (key, value) = line.split([';', '#']).next()?.split_once('=')?;
    Some((key.trim(), value.trim()))
}

fn in_text(text: &str, key: &str) -> Option<String> {
    let mut of = text.lines().filter_map(entry).filter(|(k, _)| *k == key);
    of.next_back().map(|(_, v)| v.to_owned()).filter(|v| !v.is_empty())
}

/// `key = value` in the place of the key's last line, or behind the header
/// of the pictures' options.
fn with(text: &str, key: &str, value: &str) -> String {
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let line = format!("{key} = {value}");
    let has = lines.iter().rposition(|l| entry(l).is_some_and(|(k, _)| k == key));
    match has {
        Some(i) => lines[i] = line,
        None => match lines.iter().position(|l| l.trim() == "[picture]") {
            Some(i) => lines.insert(i + 1, line),
            None => lines.extend(["[picture]".to_owned(), line]),
        },
    }
    lines.join("\n") + "\n"
}

pub(super) fn values(s: &State) -> Vec<String> {
    let native = std::fs::read_to_string(s.path.with_file_name(NATIVE)).unwrap_or_default();
    let of = |k: usize| match place(k).map(|o| &s.opts[o]) {
        Some(o) => fixed(o).or_else(|| o.wanted.map(|i| o.def.choices[i].text.to_owned())),
        None => in_text(&native, EXTRA[k].field.key),
    };
    (0..EXTRA.len()).map(|k| or_first(k, of(k))).collect()
}

/// What the environment says.
fn fixed(o: &Opt) -> Option<String> {
    o.env.as_ref().map(|(_, v)| o.number(*v))
}

pub(super) fn here(_s: &State, k: usize) -> bool {
    place(k).is_some()
}

pub(super) fn live(s: &State, k: usize) -> bool {
    place(k).is_some_and(|o| !matches!(s.opts[o].when(s.live), When::Start(_)))
}

pub(super) fn running(s: &State, k: usize) -> Option<String> {
    let o = &s.opts[place(k)?];
    let pick = o.queued.unwrap_or(o.running);
    Some(or_first(k, fixed(o).or_else(|| pick.map(|i| o.def.choices[i].text.to_owned()))))
}

pub(super) fn set(s: &mut State, k: usize, to: &str) -> Result<(), String> {
    let key = EXTRA[k].field.key;
    let Some(o) = place(k) else {
        let path = s.path.with_file_name(NATIVE);
        let text = std::fs::read_to_string(&path)
            .map_err(|_| "Choose the Native engine in the VOID launcher once, then this can be saved.".to_owned())?;
        return super::save(&path, &with(&text, key, to)).map_err(|e| format!("Could not save: {e}"));
    };
    if s.opts[o].env.is_some() {
        return Err(format!("{} in the environment sets this.", s.opts[o].def.env.unwrap_or(key)));
    }
    let pick = super::parse(s.opts[o].def, to).ok_or_else(|| format!("{key} can't be {to}"))?;
    menu::change(s, o, pick);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_option_of_this_engine_has_the_menus_choices() {
        for (k, e) in EXTRA.iter().enumerate() {
            assert_eq!(e.field.choices.len(), e.names.len(), "{}", e.field.key);
            assert_eq!(place(k).is_none(), e.classic.is_empty(), "{}", e.field.key);
            if let Some(o) = place(k) {
                for to in e.field.choices {
                    assert!(super::super::parse(&SETTINGS[o], to).is_some(), "{} = {to}", e.field.key);
                }
            }
        }
    }

    #[test]
    fn the_other_engines_file_keeps_its_lines() {
        let text = "; mine\n[picture]\nvignette = on ; as it was\nupscaler = dlss\n";
        let new = with(&with(text, "vignette", "off"), "hdr", "on");
        assert_eq!(new, "; mine\n[picture]\nhdr = on\nvignette = off\nupscaler = dlss\n");
        assert_eq!((in_text(&new, "vignette").as_deref(), in_text(&new, "lens_flare")), (Some("off"), None));
    }
}
