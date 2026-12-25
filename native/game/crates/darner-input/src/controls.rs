//! VOID's keys and options for mouse and keyboard, as 1.0.5 has them (its `gameinput/mouse.rs`): the rows of F10 -> Controls, the three profiles, and
//! `controls.ini`, which both engines and the launcher read and write.
//!
//! The rest of this crate works with `bindings.ini`, which has a line for each button of a pad. Its lines for keys are made of `controls.ini` here
//! ([`follow`]): when the game starts, and after every change. A key presses the button that its row names, whatever layout the game has for pads.
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use darner_core::text::read as text_of;

use crate::mnk;
pub use crate::vehicle::{AutoCenterMode, auto_center_hook_active};
use crate::vehicle::Seat;

const MIN_SENS: f32 = 0.05;
const MAX_SENS: f32 = 10.0;
/// On foot, in a vehicle, in an aircraft, in puzzles.
const CONTEXT_SENS_KEYS: [&str; 4] = [
    "sensitivity_on_foot", "sensitivity_driving", "sensitivity_aircraft", "sensitivity_puzzles",
];
/// How far the mouse turns the camera there, in times of what is usual.
static CONTEXT_SENS: [AtomicU32; 4] = [const { AtomicU32::new(0x3f80_0000) }; 4];
/// Classic has the same key: the mouse speed while a gun is aimed on foot, times that of on foot.
const AIM_SENS_KEY: &str = "ads_sensitivity";
static AIM_SENS: AtomicU32 = AtomicU32::new(0x3f80_0000);

#[derive(Clone, Copy, Debug)]
pub struct ControlMeta {
    pub key: &'static str,
    pub aliases: &'static [&'static str],
    pub label: &'static str,
    pub default_text: &'static str,
}

/// Ordered list of controls editable live in `F10 -> Controls`.
pub const CONTROLS: &[ControlMeta] = &[
    ControlMeta {
        key: "move_up",
        aliases: &["moveup"],
        label: "Move forward / Gas",
        default_text: "W",
    },
    ControlMeta {
        key: "move_down",
        aliases: &["movedown"],
        label: "Move backward / Brake",
        default_text: "S",
    },
    ControlMeta {
        key: "move_left",
        aliases: &["moveleft"],
        label: "Move left / Steer left",
        default_text: "A",
    },
    ControlMeta {
        key: "move_right",
        aliases: &["moveright"],
        label: "Move right / Steer right",
        default_text: "D",
    },
    ControlMeta {
        key: "sprint",
        aliases: &["a"],
        label: "Sprint / Handbrake (A)",
        default_text: "Shift",
    },
    ControlMeta {
        key: "jump",
        aliases: &["x"],
        label: "Jump / Melee (X)",
        default_text: "Space",
    },
    ControlMeta {
        key: "reload",
        aliases: &["b"],
        label: "Reload / Cancel (B)",
        default_text: "R",
    },
    ControlMeta {
        key: "enter_vehicle",
        aliases: &["y"],
        label: "Enter / Hijack (Y)",
        default_text: "F",
    },
    ControlMeta {
        key: "interact",
        aliases: &[],
        label: "Interact (D-pad Right)",
        default_text: "E",
    },
    ControlMeta {
        key: "weapon_wheel",
        aliases: &["lb"],
        label: "Weapon wheel (LB)",
        default_text: "Tab",
    },
    ControlMeta {
        key: "cover",
        aliases: &["rb"],
        label: "Cover / Car fire (RB)",
        default_text: "Q",
    },
    ControlMeta {
        key: "crouch",
        aliases: &["ls"],
        label: "Crouch / Horn (LS)",
        default_text: "Ctrl",
    },
    ControlMeta {
        key: "look_behind",
        aliases: &["rs"],
        label: "Look behind (RS)",
        default_text: "C",
    },
    ControlMeta {
        key: "focus",
        aliases: &[],
        label: "Focus / Special (LS+RS)",
        default_text: "CapsLock",
    },
    ControlMeta {
        key: "menu",
        aliases: &["start"],
        label: "Pause / Menu (Start)",
        default_text: "Esc",
    },
    ControlMeta {
        key: "view",
        aliases: &["back", "select"],
        label: "Camera / View (Back)",
        default_text: "V",
    },
    ControlMeta {
        key: "dpad_up",
        aliases: &["dpadup"],
        label: "D-pad Up (Phone)",
        default_text: "Up",
    },
    ControlMeta {
        key: "dpad_down",
        aliases: &["dpaddown"],
        label: "D-pad Down",
        default_text: "Down",
    },
    ControlMeta {
        key: "dpad_left",
        aliases: &["dpadleft"],
        label: "D-pad Left",
        default_text: "Left",
    },
    ControlMeta {
        key: "dpad_right",
        aliases: &["dpadright"],
        label: "D-pad Right",
        default_text: "Right",
    },
    ControlMeta {
        key: "shoot_key",
        aliases: &["rt"],
        label: "Shoot fallback (RT)",
        default_text: "X",
    },
    ControlMeta {
        key: "aim_key",
        aliases: &["lt"],
        label: "Aim fallback (LT)",
        default_text: "Z",
    },
    ControlMeta {
        key: "handbrake",
        aliases: &[],
        label: "Driving handbrake (A)",
        default_text: "Space",
    },
    ControlMeta {
        key: "right_stick_mouse",
        aliases: &["rightstickmouse"],
        label: "Mouse -> Right stick",
        default_text: "Alt",
    },
    ControlMeta {
        key: "walk",
        aliases: &[],
        label: "Walk (hold)",
        default_text: "none",
    },
    ControlMeta {
        key: "horn",
        aliases: &[],
        label: "Horn (in vehicle)",
        default_text: "none",
    },
    ControlMeta {
        key: "radio_wheel",
        aliases: &[],
        label: "Radio / vehicle menu (in vehicle)",
        default_text: "none",
    },
    ControlMeta {
        key: "headlights",
        aliases: &[],
        label: "Headlights (in vehicle)",
        default_text: "none",
    },
    ControlMeta {
        key: "left_stick_drag",
        aliases: &[],
        label: "Puzzle drag: left stick (hold)",
        default_text: "none",
    },
    ControlMeta {
        key: "right_stick_drag",
        aliases: &[],
        label: "Puzzle drag: right stick (hold)",
        default_text: "none",
    },
    ControlMeta {
        key: "flight_throttle_up",
        aliases: &[],
        label: "Aircraft: throttle up / climb",
        default_text: "none",
    },
    ControlMeta {
        key: "flight_throttle_down",
        aliases: &[],
        label: "Aircraft: throttle down / descend",
        default_text: "none",
    },
    ControlMeta {
        key: "flight_yaw_left",
        aliases: &[],
        label: "Aircraft: yaw left (X)",
        default_text: "none",
    },
    ControlMeta {
        key: "flight_yaw_right",
        aliases: &[],
        label: "Aircraft: yaw right (B)",
        default_text: "none",
    },
    ControlMeta {
        key: "flight_pitch_down",
        aliases: &[],
        label: "Aircraft: pitch forward (nose down)",
        default_text: "none",
    },
    ControlMeta {
        key: "flight_pitch_up",
        aliases: &[],
        label: "Aircraft: pitch back (nose up)",
        default_text: "none",
    },
    ControlMeta {
        key: "flight_roll_left",
        aliases: &[],
        label: "Aircraft: roll left",
        default_text: "none",
    },
    ControlMeta {
        key: "flight_roll_right",
        aliases: &[],
        label: "Aircraft: roll right",
        default_text: "none",
    },
    ControlMeta {
        key: "flight_fire",
        aliases: &[],
        label: "Aircraft: fire (RB)",
        default_text: "none",
    },
    ControlMeta {
        key: "flight_gear",
        aliases: &[],
        label: "Aircraft: landing gear (L3)",
        default_text: "none",
    },
    ControlMeta { key: "confirm", aliases: &[], label: "Confirm (A)", default_text: "Enter" },
    ControlMeta { key: "cancel", aliases: &[], label: "Cancel (B)", default_text: "Backspace" },
    ControlMeta { key: "pause", aliases: &[], label: "Pause (Start)", default_text: "P" },
    ControlMeta { key: "map", aliases: &[], label: "Map (Start)", default_text: "M" },
];

fn parse_vk(name: &str) -> Option<u8> {
    let s = name.trim().to_ascii_uppercase();
    if s.len() == 1 {
        let b = s.as_bytes()[0];
        if b.is_ascii_alphanumeric() {
            return Some(b);
        }
    }
    if let Some(hex) = s.strip_prefix("0X") {
        if let Ok(v) = u8::from_str_radix(hex, 16) {
            return Some(v);
        }
    }
    match s.as_str() {
        "MOUSE1" | "LMB" | "LEFTMOUSE" => Some(0x01),
        "MOUSE2" | "RMB" | "RIGHTMOUSE" => Some(0x02),
        "MOUSE3" | "MMB" => Some(0x04),
        "MOUSE4" | "XBUTTON1" => Some(0x05),
        "MOUSE5" | "XBUTTON2" => Some(0x06),
        "SPACE" | "SPACEBAR" => Some(0x20),
        "SHIFT" => Some(0x10),
        "LSHIFT" | "LEFT_SHIFT" | "LEFTSHIFT" => Some(0xA0),
        "RSHIFT" | "RIGHT_SHIFT" | "RIGHTSHIFT" => Some(0xA1),
        "CTRL" | "CONTROL" => Some(0x11),
        "LCTRL" | "LCONTROL" | "LEFT_CTRL" | "LEFTCTRL" => Some(0xA2),
        "RCTRL" | "RCONTROL" | "RIGHT_CTRL" | "RIGHTCTRL" => Some(0xA3),
        "ALT" | "MENU" => Some(0x12),
        "LALT" | "LMENU" | "LEFT_ALT" | "LEFTALT" => Some(0xA4),
        "RALT" | "RMENU" | "RIGHT_ALT" | "RIGHTALT" => Some(0xA5),
        "TAB" => Some(0x09),
        "ENTER" | "RETURN" => Some(0x0D),
        "ESC" | "ESCAPE" => Some(0x1B),
        "BACKSPACE" | "BACK" => Some(0x08),
        "UP" | "ARROW_UP" => Some(0x26),
        "DOWN" | "ARROW_DOWN" => Some(0x28),
        "LEFT" | "ARROW_LEFT" => Some(0x25),
        "RIGHT" | "ARROW_RIGHT" => Some(0x27),
        "CAPSLOCK" | "CAPS" => Some(0x14),
        "INSERT" | "INS" => Some(0x2D),
        "DELETE" | "DEL" => Some(0x2E),
        "HOME" => Some(0x24),
        "END" => Some(0x23),
        "PAGEUP" | "PGUP" => Some(0x21),
        "PAGEDOWN" | "PGDN" => Some(0x22),
        "F1" => Some(0x70),
        "F2" => Some(0x71),
        "F3" => Some(0x72),
        "F4" => Some(0x73),
        "F5" => Some(0x74),
        "F6" => Some(0x75),
        "F7" => Some(0x76),
        "F8" => Some(0x77),
        "F9" => Some(0x78),
        "F10" => Some(0x79),
        "F11" => Some(0x7A),
        "F12" => Some(0x7B),
        "NUM0" | "NUMPAD0" => Some(0x60),
        "NUM1" | "NUMPAD1" => Some(0x61),
        "NUM2" | "NUMPAD2" => Some(0x62),
        "NUM3" | "NUMPAD3" => Some(0x63),
        "NUM4" | "NUMPAD4" => Some(0x64),
        "NUM5" | "NUMPAD5" => Some(0x65),
        "NUM6" | "NUMPAD6" => Some(0x66),
        "NUM7" | "NUMPAD7" => Some(0x67),
        "NUM8" | "NUMPAD8" => Some(0x68),
        "NUM9" | "NUMPAD9" => Some(0x69),
        "NUMMULTIPLY" | "NUMPADMULTIPLY" | "NUM*" => Some(0x6A),
        "NUMADD" | "NUMPADADD" | "NUMPLUS" | "NUM+" => Some(0x6B),
        "NUMSUBTRACT" | "NUMPADSUBTRACT" | "NUMMINUS" | "NUM-" => Some(0x6D),
        "NUMDECIMAL" | "NUMPADDECIMAL" | "NUM." => Some(0x6E),
        "NUMDIVIDE" | "NUMPADDIVIDE" | "NUM/" => Some(0x6F),
        "MINUS" | "-" => Some(0xBD),
        "EQUALS" | "PLUS" | "=" => Some(0xBB),
        "COMMA" | "," => Some(0xBC),
        "PERIOD" | "DOT" | "." => Some(0xBE),
        "SLASH" | "/" => Some(0xBF),
        "SEMICOLON" | ";" => Some(0xBA),
        "LBRACKET" | "[" => Some(0xDB),
        "RBRACKET" | "]" => Some(0xDD),
        "BACKSLASH" | "\\" => Some(0xDC),
        "GRAVE" | "TILDE" | "`" => Some(0xC0),
        "QUOTE" | "'" => Some(0xDE),
        _ => None,
    }
}

fn vk_name(vk: u8) -> String {
    if vk.is_ascii_uppercase() || vk.is_ascii_digit() {
        return (vk as char).to_string();
    }
    match vk {
        0x01 => "Mouse1".to_owned(),
        0x02 => "Mouse2".to_owned(),
        0x04 => "Mouse3".to_owned(),
        0x05 => "Mouse4".to_owned(),
        0x06 => "Mouse5".to_owned(),
        0x20 => "Space".to_owned(),
        0x10 => "Shift".to_owned(),
        0xA0 => "LShift".to_owned(),
        0xA1 => "RShift".to_owned(),
        0x11 => "Ctrl".to_owned(),
        0xA2 => "LCtrl".to_owned(),
        0xA3 => "RCtrl".to_owned(),
        0x12 => "Alt".to_owned(),
        0xA4 => "LAlt".to_owned(),
        0xA5 => "RAlt".to_owned(),
        0x09 => "Tab".to_owned(),
        0x0D => "Enter".to_owned(),
        0x1B => "Esc".to_owned(),
        0x08 => "Backspace".to_owned(),
        0x26 => "Up".to_owned(),
        0x28 => "Down".to_owned(),
        0x25 => "Left".to_owned(),
        0x27 => "Right".to_owned(),
        0x14 => "CapsLock".to_owned(),
        0x2D => "Insert".to_owned(),
        0x2E => "Delete".to_owned(),
        0x24 => "Home".to_owned(),
        0x23 => "End".to_owned(),
        0x21 => "PageUp".to_owned(),
        0x22 => "PageDown".to_owned(),
        0x70..=0x7B => format!("F{}", vk - 0x70 + 1),
        0x60..=0x69 => format!("Num{}", vk - 0x60),
        0x6A => "NumMultiply".to_owned(),
        0x6B => "NumAdd".to_owned(),
        0x6D => "NumSubtract".to_owned(),
        0x6E => "NumDecimal".to_owned(),
        0x6F => "NumDivide".to_owned(),
        0xBD => "Minus".to_owned(),
        0xBB => "Equals".to_owned(),
        0xBC => "Comma".to_owned(),
        0xBE => "Period".to_owned(),
        0xBF => "Slash".to_owned(),
        0xBA => "Semicolon".to_owned(),
        0xDB => "LBracket".to_owned(),
        0xDD => "RBracket".to_owned(),
        0xDC => "Backslash".to_owned(),
        0xC0 => "Grave".to_owned(),
        0xDE => "Quote".to_owned(),
        other => format!("0x{other:02X}"),
    }
}

fn normalize_rebind_vk(vk: u8) -> u8 {
    match vk {
        0xA0 | 0xA1 => 0x10, // LShift / RShift -> Shift
        0xA2 | 0xA3 => 0x11, // LCtrl / RCtrl -> Ctrl
        0xA4 | 0xA5 => 0x12, // LAlt / RAlt -> Alt
        other => other,
    }
}

fn parse_ini_text(text: &str) -> HashMap<String, String> {
    let mut custom = HashMap::new();
    for line in text.trim_start_matches('\u{FEFF}').lines() {
        let t = line.split([';', '#']).next().unwrap_or("").trim();
        if t.is_empty() || t.starts_with('[') {
            continue;
        }
        if let Some((k, v)) = t.split_once('=') {
            let key = k.trim().trim_start_matches('\u{FEFF}').to_ascii_lowercase();
            let val = v.trim().to_owned();
            if !key.is_empty() && !val.is_empty() {
                custom.insert(key, val);
            }
        }
    }
    custom
}

/// Updates `key = value` inside an INI text in place while preserving comments,
/// sections, and unrelated lines. Removes duplicate `aliases` so old alias keys
/// cannot shadow a newly edited value.
fn upsert_ini_key(text: &str, key: &str, aliases: &[&str], value: &str) -> String {
    let matches_target = |k: &str| -> bool {
        k.eq_ignore_ascii_case(key) || aliases.iter().any(|a| k.eq_ignore_ascii_case(a))
    };
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out_lines: Vec<String> = Vec::new();
    let mut replaced = false;
    for raw_line in text.trim_start_matches('\u{FEFF}').lines() {
        let trimmed = raw_line.trim();
        let code = trimmed.split([';', '#']).next().unwrap_or("").trim();
        if !code.is_empty()
            && !code.starts_with('[')
            && let Some((lhs, _)) = code.split_once('=')
            && matches_target(lhs.trim())
        {
            if !replaced {
                out_lines.push(format!("{key} = {value}"));
                replaced = true;
            }
            continue;
        }
        out_lines.push(raw_line.to_owned());
    }
    if !replaced {
        if out_lines.is_empty() {
            out_lines.push("# Mouse & Keyboard controls for VOID (editable live via F10 -> Controls)".to_owned());
        }
        out_lines.push(format!("{key} = {value}"));
    }
    let mut joined = out_lines.join(eol);
    joined.push_str(eol);
    joined
}

/// The file, as it was read and changed since.
struct LiveStore {
    path: PathBuf,
    raw_text: String,
    entries: HashMap<String, String>,
    profile: Profile,
    keyboard_driving: bool,
}

/// What a file says for this row: the keys it names, or those it has without a line.
fn row_keys(entries: &HashMap<String, String>, m: &ControlMeta) -> Vec<u8> {
    let known = |text: &str| -> Vec<u8> {
        let mut keys = Vec::new();
        for vk in text.split(',').filter_map(|part| parse_vk(part.trim())) {
            if !keys.contains(&vk) {
                keys.push(vk);
            }
        }
        keys
    };
    for name in std::iter::once(m.key).chain(m.aliases.iter().copied()) {
        let Some(said) = entries.get(name).map(|said| said.trim()) else { continue };
        if no_key(said) {
            return Vec::new();
        }
        let keys = known(said);
        if !keys.is_empty() {
            return keys;
        }
    }
    known(m.default_text)
}

/// All rows' keys, in their order, and those for X that `melee` adds.
fn all_keys(entries: &HashMap<String, String>) -> Vec<Vec<u8>> {
    let melee = ControlMeta { key: "melee", aliases: &[], label: "", default_text: "none" };
    CONTROLS.iter().chain([&melee]).map(|m| row_keys(entries, m)).collect()
}

fn no_key(text: &str) -> bool {
    text.eq_ignore_ascii_case("none") || text.eq_ignore_ascii_case("unbound")
}

fn is_on(text: &str) -> bool {
    matches!(text.trim().to_ascii_lowercase().as_str(), "1" | "true" | "on" | "yes")
}

fn load(path: PathBuf, text: String) -> LiveStore {
    let mut raw_text = text;
    let mut entries = parse_ini_text(&raw_text);
    let profile = infer_profile(&entries);
    // A profile's file from before it got more keys: it takes the new ones.
    let filled = with_preset_additions(&entries, profile);
    for &k in PRESET_ADDITIONS {
        if let Some(v) = filled.get(k).filter(|_| !entries.contains_key(k)) {
            raw_text = upsert_ini_key(&raw_text, k, &[], v);
        }
    }
    entries = filled;
    let keyboard_driving = entries.get("keyboard_driving").map_or(profile == Profile::Classic, |v| is_on(v));
    LiveStore { path, raw_text, entries, profile, keyboard_driving }
}

fn store() -> MutexGuard<'static, LiveStore> {
    static STORE: OnceLock<Mutex<LiveStore>> = OnceLock::new();
    let store = STORE.get_or_init(|| {
        let path = crate::controls_ini::path();
        let text = path.as_deref().and_then(|path| text_of(path).ok()).unwrap_or_default();
        let live = load(path.unwrap_or_else(|| PathBuf::from("controls.ini")), text);
        tracing::info!(file = %live.path.display(), profile = live.profile.as_str(), entries = live.entries.len(), "mouse and keyboard: controls.ini");
        Mutex::new(live)
    });
    store.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The keys and options of `controls.ini` count from now on, in every part of this crate that has some of them.
pub fn follow() {
    let live = store();
    apply(&live);
    if let Err(e) = mnk::take_lines(&lines_of(&live)) {
        tracing::warn!("mouse and keyboard: what controls.ini says could not be put into bindings.ini: {e}");
    }
}

/// What does not go through `bindings.ini`.
fn apply(live: &LiveStore) {
    for (context, times) in CONTEXT_SENS.iter().enumerate() {
        times.store(sensitivity_of(&live.entries, context).to_bits(), Ordering::Relaxed);
    }
    AIM_SENS.store(aim_sensitivity_of(&live.entries).to_bits(), Ordering::Relaxed);
    crate::vehicle::set_auto_center_delay(void_camera_delay_from(&live.entries));
    let keys = |name: &str| CONTROLS.iter().find(|m| m.key == name).map(|m| names(&row_keys(&live.entries, m)));
    crate::actions::bind(|name| keys(name).or_else(|| live.entries.get(name).cloned()));
}

fn sensitivity_of(entries: &HashMap<String, String>, context: usize) -> f32 {
    let number = |name: &str| entries.get(name).and_then(|v| v.parse::<f32>().ok()).filter(|v| v.is_finite());
    let legacy = || number("sensitivity").or_else(|| number("mouse_sensitivity")).filter(|v| *v >= 0.01).unwrap_or(1.0);
    match number(CONTEXT_SENS_KEYS[context]) {
        Some(own) => own.clamp(MIN_SENS, MAX_SENS),
        None if context == 3 => 1.0,
        None => legacy(),
    }
}

fn aim_sensitivity_of(entries: &HashMap<String, String>) -> f32 {
    let own = entries.get(AIM_SENS_KEY).and_then(|v| v.parse::<f32>().ok()).filter(|v| v.is_finite());
    own.unwrap_or(1.0).clamp(0.1, 2.0)
}

/// By how much the mouse is faster (or slower) while a gun is aimed on foot.
pub fn aim_sensitivity() -> f32 {
    f32::from_bits(AIM_SENS.load(Ordering::Relaxed))
}

pub fn set_aim_sensitivity(sens: f32) -> Result<PathBuf, String> {
    if !sens.is_finite() { return Err("Invalid aim sensitivity".into()); }
    let val = format!("{:.2}", sens.clamp(0.1, 2.0));
    mutate_and_save(|s| {
        s.entries.insert(AIM_SENS_KEY.to_owned(), val.clone());
        s.raw_text = upsert_ini_key(&s.raw_text, AIM_SENS_KEY, &[], &val);
    })
}

/// Mouse speed there: 0 on foot, 1 in a vehicle, 2 in an aircraft, 3 in puzzles.
pub fn context_sensitivity(context: usize) -> f32 {
    CONTEXT_SENS.get(context).map_or(1.0, |times| f32::from_bits(times.load(Ordering::Relaxed)))
}

/// Which of them it is for somebody in this seat.
pub fn mouse_context(seat: Seat) -> usize {
    match seat {
        Seat::None => 0,
        Seat::Driver | Seat::BoatDriver | Seat::Passenger => 1,
        Seat::AircraftPilot => 2,
    }
}

/// Keys as `bindings.ini` names them.
fn names(keys: &[u8]) -> String {
    if keys.is_empty() { "none".to_owned() } else { keys.iter().map(|&vk| mnk::vk_name(vk)).collect::<Vec<_>>().join(", ") }
}

/// A line of `bindings.ini`, and the rows that make it up.
const MADE_OF: &[(&str, &[&str])] = &[
    ("MoveUp", &["move_up"]),
    ("MoveDown", &["move_down"]),
    ("MoveLeft", &["move_left"]),
    ("MoveRight", &["move_right"]),
    ("A", &["sprint", "confirm"]),
    ("B", &["reload", "cancel"]),
    ("X", &["jump", "melee"]),
    ("Y", &["enter_vehicle"]),
    ("LB", &["weapon_wheel"]),
    ("RB", &["cover"]),
    ("LS", &["crouch"]),
    ("RS", &["look_behind"]),
    ("LT", &["aim_key"]),
    ("RT", &["shoot_key"]),
    ("Menu", &["menu", "pause", "map"]),
    ("View", &["view"]),
    ("DpadUp", &["dpad_up"]),
    ("DpadDown", &["dpad_down"]),
    ("DpadLeft", &["dpad_left"]),
    ("DpadRight", &["interact", "dpad_right"]),
    ("Focus", &["focus"]),
    ("Walk", &["walk"]),
    ("Handbrake", &["handbrake"]),
    ("RightStickMouse", &["right_stick_mouse"]),
    ("Horn", &["horn"]),
    ("Headlights", &["headlights"]),
];
/// The lines that take one key.
const ONE_KEY: &[&str] = &["Handbrake", "RightStickMouse", "Horn", "Headlights"];
/// The mouse's two buttons for the triggers, and what presses these too while it is no key of a row: the mouse's others and the first digits.
const ALWAYS: &[(&str, u8)] = &[
    ("LT", 2), ("RT", 1), ("RS", 4), ("LB", 5), ("RB", 6), ("DpadUp", b'1'), ("DpadDown", b'2'), ("DpadLeft", b'3'), ("DpadRight", b'4'),
];
/// What `bindings.ini` has keys for and VOID has no row: no key does it. (The keys for flying are in `actions`.)
const NO_ROW: &[&str] = &[
    "Sprint", "QuickThrow", "SwitchShoulder", "Dive", "LookUp", "LookDown", "LookLeft", "LookRight", "AircraftYawLeft", "AircraftYawRight",
    "AircraftPitchForward", "AircraftPitchBack", "AircraftGear",
];

/// The lines of `bindings.ini` for what `controls.ini` says.
fn lines_of(live: &LiveStore) -> Vec<(&'static str, String)> {
    let keys = all_keys(&live.entries);
    let of = |row: &str| CONTROLS.iter().position(|m| m.key == row).map_or(&keys[CONTROLS.len()], |i| &keys[i]);
    let mut lines = Vec::new();
    for &(line, rows) in MADE_OF {
        let always = ALWAYS.iter().filter(|(of, _)| *of == line).map(|&(_, vk)| vk);
        let always = always.filter(|vk| *vk < 4 || !keys.iter().flatten().any(|key| key == vk));
        let mut on: Vec<u8> = Vec::new();
        let mouse_first = matches!(line, "LT" | "RT");
        let rows = rows.iter().flat_map(|row| of(row)).copied();
        let all: Vec<u8> = if mouse_first { always.chain(rows).collect() } else { rows.chain(always).collect() };
        for vk in all {
            if !on.contains(&vk) {
                on.push(vk);
            }
        }
        if ONE_KEY.contains(&line) {
            on.truncate(1);
        }
        lines.push((line, names(&on)));
    }
    lines.extend(NO_ROW.iter().map(|&line| (line, "none".to_owned())));
    let said = |name: &str| live.entries.get(name).map(String::as_str);
    lines.push(("AutoPadLayout", "0".into()));
    lines.push(("KeyboardDriving", u8::from(live.keyboard_driving).to_string()));
    lines.push(("VehicleAutoCenter", if vehicle_auto_center_of(&live.entries) { "auto" } else { "off" }.into()));
    lines.push(("InvertY", u8::from(said("invert_y").is_some_and(is_on)).to_string()));
    lines.push(("AimSensitivity", format!("{:.6}", mnk::DEFAULT_AIM_SENSITIVITY * sensitivity_of(&live.entries, 0))));
    if let Some(scale) = said("walk_scale").and_then(|v| v.parse::<f32>().ok()).filter(|n| (0.05..=1.0).contains(n)) {
        lines.push(("WalkScale", scale.to_string()));
    }
    lines
}

fn vehicle_auto_center_of(entries: &HashMap<String, String>) -> bool {
    entries.get("vehicle_auto_center").and_then(|v| AutoCenterMode::parse(v)) != Some(AutoCenterMode::Off)
}

pub fn vehicle_auto_center() -> bool {
    vehicle_auto_center_of(&store().entries)
}

pub fn keyboard_driving_wanted() -> bool {
    store().keyboard_driving
}

/// Lines of the file that are no key and no option of F10's.
pub(crate) fn keep_lines(lines: &[(&str, String)]) -> Result<PathBuf, String> {
    mutate_and_save(|s| {
        for (name, value) in lines {
            s.entries.insert((*name).to_owned(), value.clone());
            s.raw_text = upsert_ini_key(&s.raw_text, name, &[], value);
        }
    })
}

/// Changes something: it counts at once and is saved.
fn mutate_and_save(f: impl FnOnce(&mut LiveStore)) -> Result<PathBuf, String> {
    let mut live = store();
    f(&mut live);
    apply(&live);
    let lines = lines_of(&live);
    mnk::save_atomic(&live.path, &live.raw_text).map_err(|e| e.to_string())?;
    // (Without keyboard and mouse there is no bindings.ini to follow it.)
    if mnk::enabled() {
        mnk::take_lines(&lines)?;
    }
    Ok(live.path.clone())
}

pub fn set_context_sensitivity(context: usize, sens: f32) -> Result<PathBuf, String> {
    let key = *CONTEXT_SENS_KEYS.get(context).ok_or("Unknown mouse context")?;
    if !sens.is_finite() { return Err("Invalid mouse sensitivity".into()); }
    let val = format!("{:.2}", sens.clamp(MIN_SENS, MAX_SENS));
    mutate_and_save(|s| {
        s.entries.insert(key.to_owned(), val.clone());
        s.raw_text = upsert_ini_key(&s.raw_text, key, &[], &val);
    })
}

fn void_camera_delay_from(entries: &HashMap<String,String>) -> f32 {
    entries.get("vehicle_auto_center_delay").and_then(|v|v.parse::<f32>().ok())
        .filter(|v|v.is_finite()).unwrap_or(1.5).clamp(0.0,10.0)
}
pub fn void_camera_delay() -> f32 {
    void_camera_delay_from(&store().entries)
}
pub fn void_set_camera_delay(delay:f32) -> Result<PathBuf,String> {
    let delay=if delay.is_finite(){delay.clamp(0.0,10.0)}else{1.5};
    mutate_and_save(|s| {
        let value=format!("{delay:.1}");
        s.entries.insert("vehicle_auto_center_delay".into(),value.clone());
        s.raw_text=upsert_ini_key(&s.raw_text,"vehicle_auto_center_delay",&[],&value);
    })
}
pub fn set_vehicle_auto_center_mode(mode: AutoCenterMode) -> Result<PathBuf, String> {
    // (The console's own recentering at once is not among VOID's choices.)
    let val = if mode == AutoCenterMode::Off { "0" } else { "auto" };
    mutate_and_save(|s| {
        s.entries.insert("vehicle_auto_center".to_owned(), val.to_owned());
        s.raw_text = upsert_ini_key(&s.raw_text, "vehicle_auto_center", &[], val);
    })
}

/// Whether W/S drive the vehicle's throttle and brake.
pub fn set_keyboard_driving(on: bool) -> Result<PathBuf, String> {
    mutate_and_save(|s| {
        s.keyboard_driving = on;
        let val = if on { "1" } else { "0" };
        s.entries
            .insert("keyboard_driving".to_owned(), val.to_owned());
        s.raw_text = upsert_ini_key(&s.raw_text, "keyboard_driving", &[], val);
    })
}

pub fn format_binding(control_key: &str) -> String {
    let guard = store();
    let Some(meta) = CONTROLS.iter().find(|m| m.key == control_key) else {
        return "(unknown)".to_owned();
    };
    let lookup = std::iter::once(meta.key)
        .chain(meta.aliases.iter().copied())
        .find_map(|k| guard.entries.get(k));
    match lookup {
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.eq_ignore_ascii_case("none") || trimmed.eq_ignore_ascii_case("unbound") {
                "(unbound)".to_owned()
            } else {
                let names: Vec<String> = trimmed
                    .split(',')
                    .filter_map(|p| parse_vk(p.trim()).map(vk_name))
                    .collect();
                if names.is_empty() {
                    meta.default_text.to_owned()
                } else {
                    names.join(", ")
                }
            }
        }
        None if meta.default_text == "none" => "(unbound)".to_owned(),
        None => meta.default_text.to_owned(),
    }
}

fn void_prepare_custom(s: &mut LiveStore) {
    if s.profile != Profile::Custom {
        apply_profile_to(&mut s.raw_text, &mut s.entries, Profile::Custom);
        s.profile = Profile::Custom;
    }
}
pub fn void_classic_binding(key: &str) -> &'static str {
    CLASSIC_PRESET.iter().find(|(k,_)| *k == key).map(|(_,v)| *v)
        .or_else(||CONTROLS.iter().find(|m|m.key==key).map(|m|m.default_text)).unwrap_or("none")
}
pub fn void_reset_custom() -> Result<PathBuf, String> {
    mutate_and_save(|s| {
        let names = binding_key_names();
        s.raw_text = remove_ini_keys(&s.raw_text, &names);
        s.entries.retain(|k,_| !names.contains(&k.as_str()) && !k.starts_with("void_custom_"));
        for m in CONTROLS {
            let value = void_classic_binding(m.key);
            let backup = format!("void_custom_{}",m.key);
            s.entries.insert(m.key.to_owned(),value.to_owned());
            s.entries.insert(backup.clone(),value.to_owned());
            s.raw_text = upsert_ini_key(&s.raw_text,m.key,m.aliases,value);
            s.raw_text = upsert_ini_key(&s.raw_text,&backup,&[],value);
        }
        mark_custom(s);
    })
}
pub fn rebind_control(control_key: &str, raw_vk: u8) -> Result<(String, PathBuf), String> {
    let meta = CONTROLS
        .iter()
        .find(|m| m.key == control_key)
        .ok_or_else(|| format!("unknown control: {control_key}"))?;
    let vk = normalize_rebind_vk(raw_vk);
    let name = vk_name(vk);
    let path = mutate_and_save(|s| {
        void_prepare_custom(s);
        for &alias in meta.aliases {
            s.entries.remove(alias);
        }
        s.entries.insert(meta.key.to_owned(), name.clone());
        s.raw_text = upsert_ini_key(&s.raw_text, meta.key, meta.aliases, &name);
        mark_custom(s);
    })?;
    Ok((name, path))
}

pub fn clear_control(control_key: &str) -> Result<PathBuf, String> {
    let meta = CONTROLS
        .iter()
        .find(|m| m.key == control_key)
        .ok_or_else(|| format!("unknown control: {control_key}"))?;
    mutate_and_save(|s| {
        void_prepare_custom(s);
        for &alias in meta.aliases {
            s.entries.remove(alias);
        }
        s.entries.insert(meta.key.to_owned(), "none".to_owned());
        s.raw_text = upsert_ini_key(&s.raw_text, meta.key, meta.aliases, "none");
        mark_custom(s);
    })
}

/// A key text from a settings file checked and written the way the file
/// keeps it: each key name known (`none` for unbound), none otherwise.
pub fn clean_binding(text: &str) -> Option<String> {
    let t = text.trim();
    if t.eq_ignore_ascii_case("none") || t.eq_ignore_ascii_case("unbound") {
        return Some("none".to_owned());
    }
    let names: Option<Vec<String>> = t.split(',').map(|p| parse_vk(p.trim()).map(vk_name)).collect();
    names.filter(|n| !n.is_empty()).map(|n| n.join(", "))
}

/// Several keys at once.
#[derive(Default)]
pub struct ControlsImport {
    pub profile: Option<Profile>,
    /// Control key (`CONTROLS`) and its key text (`clean_binding`'s).
    pub binds: Vec<(&'static str, String)>,
}

/// Applies the import live and saves `controls.ini` once. A profile other
/// than Custom replaces every binding first; the listed bindings come after
/// and make the profile Custom.
pub fn import_controls(c: &ControlsImport) -> Result<PathBuf, String> {
    mutate_and_save(|s| {
        if let Some(p) = c.profile {
            apply_profile_to(&mut s.raw_text, &mut s.entries, p);
            s.profile = p;
        }
        for (key, value) in &c.binds {
            let Some(meta) = CONTROLS.iter().find(|m| m.key == *key) else { continue };
            for &alias in meta.aliases {
                s.entries.remove(alias);
            }
            s.entries.insert(meta.key.to_owned(), value.clone());
            s.raw_text = upsert_ini_key(&s.raw_text, meta.key, meta.aliases, value);
            let backup = format!("void_custom_{}", meta.key);
            s.entries.insert(backup.clone(), value.clone());
            s.raw_text = upsert_ini_key(&s.raw_text, &backup, &[], value);
        }
        if !c.binds.is_empty() {
            mark_custom(s);
        }
    })
}

/// A set of key & mouse bindings the F10 Controls tab can switch between.
///
/// `Modern` is the built-in layout (a file without binding keys); `Classic` is the
/// classic PC action-game layout (`CLASSIC_PRESET`); `Custom` is whatever the file
/// says, and is what any single rebind, clear or hand-edit turns the profile into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    Modern,
    Classic,
    Custom,
}

impl Profile {
    pub fn as_str(self) -> &'static str {
        match self {
            Profile::Modern => "modern",
            Profile::Classic => "classic",
            Profile::Custom => "custom",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Profile::Modern => "Modern PC (default)",
            Profile::Classic => "Classic PC",
            Profile::Custom => "Custom",
        }
    }

    pub fn parse(text: &str) -> Option<Profile> {
        match text.trim().to_ascii_lowercase().as_str() {
            "modern" | "default" => Some(Profile::Modern),
            "classic" => Some(Profile::Classic),
            "custom" => Some(Profile::Custom),
            _ => None,
        }
    }

    /// The `controls.ini` entries the profile sets (every binding key it does
    /// not list is unbound from the file, i.e. at the built-in default).
    fn preset(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Profile::Classic => CLASSIC_PRESET,
            Profile::Modern | Profile::Custom => &[],
        }
    }
}

/// The Classic PC layout, mapped onto the title's Default pad scheme.
///
/// `controls.ini` names follow the pad buttons (`sprint` is Xbox A, ...).
/// Under the title's Default pad scheme those buttons perform different actions
/// (A jumps, L3 sprints, B crouches, X is melee, Y interacts). This table binds
/// traditional PC keys to the ini names that emit the matching pad button.
const CLASSIC_PRESET: &[(&str, &str)] = &[
    ("move_up", "W"),
    ("move_down", "S"),
    ("move_left", "A"),
    ("move_right", "D"),
    ("walk", "G"),
    // Space -> A (jump / climb; handbrake in a vehicle): the ini's `sprint`.
    ("sprint", "SPACE"),
    // The ini's `jump` is X, which is melee in this game: Mouse3 / B.
    ("jump", "MOUSE3, B"),
    // Shift -> L3 (run). Not `sprint` (that is A).
    ("crouch", "SHIFT"),
    // Ctrl -> B (crouch / rest; headlights in a vehicle, superseded by headlights=H).
    ("reload", "CTRL"),
    // F / E -> Y (interact on foot, enter / exit vehicle).
    ("enter_vehicle", "F, E"),
    ("interact", "none"),
    ("weapon_wheel", "TAB"),
    ("cover", "Q"),
    ("look_behind", "C"),
    ("focus", "CAPSLOCK"),
    ("confirm", "ENTER"),
    ("cancel", "BACKSPACE"),
    ("view", "V, M"),
    ("menu", "ESC"),
    ("pause", "P"),
    ("map", "none"),
    ("dpad_up", "UP, T"),
    ("dpad_down", "DOWN"),
    ("dpad_left", "LEFT"),
    ("dpad_right", "RIGHT"),
    ("aim_key", "Z"),
    ("shoot_key", "X"),
    ("handbrake", "SPACE"),
    ("right_stick_mouse", "ALT"),
    ("horn", "G"),
    // Q in a vehicle -> D-pad Left (radio on foot; indicator / vehicle menu at the wheel).
    ("radio_wheel", "Q"),
    ("headlights", "H"),
    // Added after the profile shipped (see `PRESET_ADDITIONS`): puzzle drag
    // on the mouse's side buttons, and classic PC flight keys (pilot seat only).
    ("left_stick_drag", "MOUSE4"),
    ("right_stick_drag", "MOUSE5"),
    // The game's aircraft keys as upstream PR #482 defines them (WASD pitch / roll,
    // Q / E yaw, Space fire; LMB / RMB stay the throttle triggers), plus the
    // numpad as classic PC games have it (NumLock on). No key is bound twice.
    ("flight_throttle_up", "NUMADD"),
    ("flight_throttle_down", "NUMSUBTRACT"),
    ("flight_yaw_left", "Q, NUM7"),
    ("flight_yaw_right", "E, NUM9"),
    ("flight_pitch_down", "W, NUM8"),
    ("flight_pitch_up", "S, NUM5"),
    ("flight_roll_left", "A, NUM4"),
    ("flight_roll_right", "D, NUM6"),
    ("flight_fire", "SPACE, NUM0"),
    ("flight_gear", "G"),
];

/// Preset keys added after `profile = classic` files were already written. A
/// file that names the profile but not these keys is still that profile:
/// the missing keys take the preset's value (filled in at load, so the
/// Classic PC profile picks up new bindings without turning Custom).
const PRESET_ADDITIONS: &[&str] = &[
    "left_stick_drag",
    "right_stick_drag",
    "flight_throttle_up",
    "flight_throttle_down",
    "flight_yaw_left",
    "flight_yaw_right",
    "flight_pitch_down",
    "flight_pitch_up",
    "flight_roll_left",
    "flight_roll_right",
    "flight_fire",
    "flight_gear",
];

/// `entries` with every [`PRESET_ADDITIONS`] key it lacks set to `p`'s value.
fn with_preset_additions(entries: &HashMap<String, String>, p: Profile) -> HashMap<String, String> {
    let mut filled = entries.clone();
    for &(k, v) in p.preset() {
        if PRESET_ADDITIONS.contains(&k) && !filled.contains_key(k) {
            filled.insert(k.to_owned(), v.to_owned());
        }
    }
    filled
}

/// Every `controls.ini` key (and alias) that binds a key or mouse button.
fn binding_key_names() -> Vec<&'static str> {
    let mut names: Vec<&'static str> = Vec::new();
    for m in CONTROLS {
        names.push(m.key);
        names.extend(m.aliases.iter().copied());
    }
    names.extend(["melee", "confirm", "cancel", "pause", "map"]);
    names
}

/// `text` without the lines that set any of `names` (comments and the rest stay).
fn remove_ini_keys(text: &str, names: &[&str]) -> String {
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let kept: Vec<&str> = text
        .trim_start_matches('\u{FEFF}')
        .lines()
        .filter(|raw_line| {
            let code = raw_line.split([';', '#']).next().unwrap_or("").trim();
            if code.is_empty() || code.starts_with('[') {
                return true;
            }
            match code.split_once('=') {
                Some((lhs, _)) => !names.iter().any(|n| lhs.trim().eq_ignore_ascii_case(n)),
                None => true,
            }
        })
        .collect();
    let mut joined = kept.join(eol);
    if !joined.is_empty() {
        joined.push_str(eol);
    }
    joined
}

/// The profile a file's entries stand for. `profile = ...` is believed only
/// while the bindings still match it; a file without the key (every file
/// from before profiles) is the Modern PC default when it binds nothing,
/// Classic PC when it holds exactly that layout, and Custom otherwise.
fn infer_profile(entries: &HashMap<String, String>) -> Profile {
    let matches = |p: Profile| {
        let preset: HashMap<String, String> = p
            .preset()
            .iter()
            .map(|&(k, v)| (k.to_owned(), v.to_owned()))
            .collect();
        all_keys(&preset) == all_keys(&with_preset_additions(entries, p))
    };
    match entries.get("profile").and_then(|v| Profile::parse(v)) {
        Some(Profile::Custom) => Profile::Custom,
        Some(p) => {
            if matches(p) {
                p
            } else {
                Profile::Custom
            }
        }
        None => [Profile::Modern, Profile::Classic]
            .into_iter()
            .find(|&p| matches(p))
            .unwrap_or(Profile::Custom),
    }
}

fn set_profile_entry(s: &mut LiveStore, p: Profile) {
    s.profile = p;
    s.entries.insert("profile".to_owned(), p.as_str().to_owned());
    s.raw_text = upsert_ini_key(&s.raw_text, "profile", &[], p.as_str());
}

/// Any edit of a single binding makes the profile Custom.
fn mark_custom(s: &mut LiveStore) {
    set_profile_entry(s, Profile::Custom);
}

/// Makes `p` the active profile in the file's text and entries: a preset
/// replaces every binding (options such as sensitivity stay), Custom only
/// names the bindings as they are.
fn apply_profile_to(raw_text: &mut String, entries: &mut HashMap<String, String>, p: Profile) {
    let current = infer_profile(entries);
    if p == current { return; }
    if current == Profile::Custom {
        for m in CONTROLS {
            let value = std::iter::once(m.key).chain(m.aliases.iter().copied())
                .find_map(|k| entries.get(k)).cloned().unwrap_or_else(||m.default_text.to_owned());
            let backup = format!("void_custom_{}", m.key);
            entries.insert(backup.clone(), value.clone());
            *raw_text = upsert_ini_key(raw_text, &backup, &[], &value);
        }
    }
    if p == Profile::Custom {
        let names = binding_key_names();
        *raw_text = remove_ini_keys(raw_text, &names);
        entries.retain(|k, _| !names.contains(&k.as_str()));
        for m in CONTROLS {
            let backup = format!("void_custom_{}", m.key);
            let value = entries.get(&backup).cloned().unwrap_or_else(||void_classic_binding(m.key).to_owned());
            entries.insert(m.key.to_owned(), value.clone());
            *raw_text = upsert_ini_key(raw_text, m.key, m.aliases, &value);
        }
    }
    if p != Profile::Custom {
        let names = binding_key_names();
        *raw_text = remove_ini_keys(raw_text, &names);
        entries.retain(|k, _| !names.contains(&k.as_str()));
        for &(k, v) in p.preset() {
            entries.insert(k.to_owned(), v.to_owned());
            *raw_text = upsert_ini_key(raw_text, k, &[], v);
        }
    }
    entries.insert("profile".to_owned(), p.as_str().to_owned());
    *raw_text = upsert_ini_key(raw_text, "profile", &[], p.as_str());
}

/// The active profile.
pub fn profile() -> Profile {
    store().profile
}

/// Switches to profile `p` and saves `controls.ini`.
pub fn set_profile(p: Profile) -> Result<PathBuf, String> {
    mutate_and_save(|s| {
        apply_profile_to(&mut s.raw_text, &mut s.entries, p);
        s.profile = p;
        if p == Profile::Classic {
            s.keyboard_driving = true;
            s.entries.insert("keyboard_driving".to_owned(), "1".to_owned());
            s.raw_text = upsert_ini_key(&s.raw_text, "keyboard_driving", &[], "1");
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(text: &str) -> LiveStore {
        load(PathBuf::from("nowhere"), text.to_owned())
    }

    fn line(live: &LiveStore, name: &str) -> String {
        lines_of(live).into_iter().rfind(|(line, _)| *line == name).unwrap_or_else(|| panic!("no {name}")).1
    }

    #[test]
    fn every_row_has_keys_and_a_place() {
        assert_eq!(CONTROLS.len(), 44);
        for m in CONTROLS {
            assert!(no_key(m.default_text) || !row_keys(&HashMap::new(), m).is_empty(), "{}", m.key);
            let made = MADE_OF.iter().any(|(_, rows)| rows.contains(&m.key));
            assert!(made || m.key.starts_with("flight_") || ["radio_wheel", "left_stick_drag", "right_stick_drag"].contains(&m.key), "{}", m.key);
        }
        for (key, value) in CLASSIC_PRESET {
            assert!(CONTROLS.iter().any(|m| m.key == *key) && (no_key(value) || clean_binding(value).is_some()), "{key} = {value}");
        }
    }

    #[test]
    fn without_a_file_the_keys_are_modern() {
        let live = of("");
        assert_eq!((live.profile, live.keyboard_driving), (Profile::Modern, false));
        assert_eq!(["A", "B", "X", "Y"].map(|n| line(&live, n)), ["Shift, Enter", "R, Backspace", "Space", "F"]);
        assert_eq!(["LB", "RB", "LS", "RS"].map(|n| line(&live, n)), ["Tab, Mouse4", "Q, Mouse5", "Ctrl", "C, Mouse3"]);
        assert_eq!(["LT", "RT", "Menu", "DpadRight"].map(|n| line(&live, n)), ["Mouse2, Z", "Mouse1, X", "Esc, P, M", "E, Right, 4"]);
        assert_eq!(["QuickThrow", "Horn", "AutoPadLayout", "KeyboardDriving", "VehicleAutoCenter"].map(|n| line(&live, n)), ["none", "none", "0", "0", "auto"]);
    }

    #[test]
    fn the_classic_profile_is_the_one_of_1_0_5() {
        let live = of("profile = classic\nenter_vehicle = F, E\nwalk = G\nsprint = Space\njump = Mouse3, B\ncrouch = Shift\nreload = Ctrl\ninteract = none\n\
            view = V, M\nmap = none\ndpad_up = Up, T\nhorn = G\nradio_wheel = Q\nheadlights = H\n");
        assert_eq!((live.profile, live.keyboard_driving), (Profile::Classic, true));
        assert_eq!(["A", "B", "X", "Y", "LS", "RS"].map(|n| line(&live, n)), ["Space, Enter", "Ctrl, Backspace", "Mouse3, B", "F, E", "Shift", "C"]);
        // The side buttons drag in puzzles there.
        assert_eq!(["LB", "RB", "View", "DpadUp", "DpadRight", "Headlights"].map(|n| line(&live, n)), ["Tab", "Q", "V, M", "Up, T, 1", "Right, 4", "H"]);
        assert!(live.raw_text.contains("flight_gear = G"), "the keys the profile got later");
    }

    #[test]
    fn one_other_key_makes_it_custom_and_custom_comes_back() {
        let mut live = of("# mine\nprofile = classic\n");
        assert_eq!(live.profile, Profile::Custom, "a profile whose keys are not there");
        let mut entries = HashMap::new();
        let mut text = String::new();
        apply_profile_to(&mut text, &mut entries, Profile::Classic);
        live = of(&text);
        assert_eq!(live.profile, Profile::Classic);
        void_prepare_custom(&mut live);
        live.entries.insert("cover".into(), "Mouse5".into());
        apply_profile_to(&mut live.raw_text, &mut live.entries, Profile::Modern);
        live.profile = Profile::Modern;
        assert_eq!(line(&live, "RB"), "Q, Mouse5");
        void_prepare_custom(&mut live);
        assert_eq!((live.profile, line(&live, "RB")), (Profile::Custom, "Mouse5".into()));
    }

    #[test]
    fn speeds_and_delay_are_read() {
        let live = of("sensitivity = 2\nsensitivity_driving = 0.5\nvehicle_auto_center = 0\nvehicle_auto_center_delay = 3.5\n");
        assert_eq!([0, 1, 2, 3].map(|c| sensitivity_of(&live.entries, c)), [2.0, 0.5, 2.0, 1.0]);
        assert_eq!(["", "ads_sensitivity = 0.6\n", "ads_sensitivity = 9\n"].map(|t| aim_sensitivity_of(&of(t).entries)), [1.0, 0.6, 2.0]);
        assert_eq!((void_camera_delay_from(&live.entries), line(&live, "VehicleAutoCenter"), line(&live, "AimSensitivity")), (3.5, "off".into(), "0.003000".into()));
    }

    #[test]
    fn bindings_ini_understands_every_line() {
        let all = "flight_throttle_up = NumAdd\nhorn = NumMultiply\ncover = F11\n";
        let lines = lines_of(&of(all));
        assert_eq!(lines.iter().find(|(name, _)| *name == "Horn").unwrap().1, "0x6A");
        let text = mnk::with_lines(mnk::DEFAULT_BINDINGS_INI, lines.iter().map(|(name, value)| (*name, value.clone())));
        assert_eq!(mnk::not_known_in(&text), Vec::<String>::new());
    }
}
