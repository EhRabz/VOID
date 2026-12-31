//! What F10's menu asks of the native engine for the game's own options ([`super::options`]): they are options of `crate::settings`, which keeps them
//! in `settings-native.ini`. The launcher's Settings read and write them there too.
use std::collections::BTreeMap;
use std::sync::OnceLock;

use darner_game::settings::{Target, When};

use super::State;
use super::options::EXTRA;
use crate::settings::{self, Shown};

/// Behind an option's text, and beside it, where there is nothing it could change.
pub(super) const ELSEWHERE: &str = "Not on this card";
pub(super) const NOT_HERE: &str = "NOT ON THIS CARD\tYour graphics card can't run this.";
pub(super) const SAVED_ELSEWHERE: &str = "Saved. Your graphics card can't run this.";

/// What was chosen as the game began, for the options that count from the start only.
static BEGAN: OnceLock<BTreeMap<&'static str, String>> = OnceLock::new();

/// What is chosen for option `k`, as `settings` has it: the name of the choice, or the first one's of the table. A switch the player leaves alone is as
/// the engine has it, which only the engine knows for sure.
fn value(k: usize, all: &[Shown]) -> String {
    let field = &EXTRA[k].field;
    let chosen = all.iter().find(|o| o.def.key == field.key).and_then(|o| {
        let fixed = o.fixed.as_ref().map(|(value, _)| value.clone());
        let engines = || (field.switch && matches!(o.def.target, Target::Field { .. })).then(|| settings::counts(field.key)).flatten();
        fixed.or_else(|| o.pick.map(|i| o.def.choices[i].text.to_owned())).or_else(engines)
    });
    chosen.unwrap_or_else(|| field.choices[field.default].to_owned())
}

/// Before the game begins, once the settings are read.
pub(super) fn begins() {
    let all = settings::shown();
    let _ = BEGAN.set(EXTRA.iter().enumerate().map(|(k, e)| (e.field.key, value(k, &all))).collect());
}

pub(super) fn values(_s: &State) -> Vec<String> {
    let all = settings::shown();
    (0..EXTRA.len()).map(|k| value(k, &all)).collect()
}

fn found(k: usize) -> Option<Shown> {
    settings::shown_one(EXTRA[k].field.key)
}

pub(super) fn here(_s: &State, k: usize) -> bool {
    found(k).is_some()
}

pub(super) fn live(_s: &State, k: usize) -> bool {
    found(k).is_some_and(|o| !matches!(o.def.when, When::Start(_)))
}

pub(super) fn running(s: &State, k: usize) -> Option<String> {
    if live(s, k) { None } else { BEGAN.get()?.get(EXTRA[k].field.key).cloned() }
}

pub(super) fn set(_s: &mut State, k: usize, to: &str) -> Result<(), String> {
    let key = EXTRA[k].field.key;
    settings::choose(key, settings::named(key, to)?)
}

#[cfg(test)]
mod tests {
    use darner_game::settings::{Page, SETTINGS, renamed_key};

    use super::*;

    #[test]
    fn the_engine_has_every_option_with_its_choices() {
        for e in EXTRA {
            let field = &e.field;
            let def = SETTINGS.iter().find(|def| def.key == field.key).unwrap_or_else(|| panic!("{}", field.key));
            assert_eq!(field.choices.len(), e.names.len(), "{}", field.key);
            for to in field.choices {
                assert!(*to == "default" || def.choices.iter().any(|c| c.text == *to), "{} = {to}", field.key);
            }
            // On or off is a switch, without a third choice that says neither.
            assert!(!matches!(field.choices, ["default", "off", "on"]), "{}", field.key);
            assert!(e.classic.is_empty() || e.classic == field.key || renamed_key(e.classic) == Some(field.key), "{}", field.key);
        }
        let of_the_page = SETTINGS.iter().filter(|def| def.page == Page::Untested);
        assert_eq!(of_the_page.clone().count(), 80);
        for def in of_the_page {
            let listed = EXTRA.iter().any(|e| e.field.key == def.key && e.tab == "Experimental");
            assert_eq!(listed, !def.ini_only(), "{}", def.key);
        }
    }
}
