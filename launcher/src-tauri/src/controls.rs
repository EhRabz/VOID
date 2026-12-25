//! VOID launcher editor for the same controls.ini used by F10.
// Control metadata, VK codec and INI helpers adapted from LarpCeption mouse.rs
// (pinned a52133514dc98c47967c915f0180b2de70d8b831); see repository LICENSE.
use super::{err,Launcher,Reply};
use std::{collections::HashMap,fs,path::Path};
use serde::Serialize;
use tauri::State;

#[derive(Clone, Copy, Debug)]
struct ControlMeta {
    key: &'static str,
    aliases: &'static [&'static str],
    label: &'static str,
    about: &'static str,
    default_text: &'static str,
}

/// Ordered list of controls editable live in `F10 -> Controls`.
const CONTROLS: &[ControlMeta] = &[
    ControlMeta {
        key: "move_up",
        aliases: &["moveup"],
        label: "Move forward / Gas",
        about: "Move forward on foot, or accelerate in a vehicle.",
        default_text: "W",
    },
    ControlMeta {
        key: "move_down",
        aliases: &["movedown"],
        label: "Move backward / Brake",
        about: "Move backward on foot, or brake/reverse in a vehicle.",
        default_text: "S",
    },
    ControlMeta {
        key: "move_left",
        aliases: &["moveleft"],
        label: "Move left / Steer left",
        about: "Strafe left on foot, or steer left in a vehicle.",
        default_text: "A",
    },
    ControlMeta {
        key: "move_right",
        aliases: &["moveright"],
        label: "Move right / Steer right",
        about: "Strafe right on foot, or steer right in a vehicle.",
        default_text: "D",
    },
    ControlMeta {
        key: "sprint",
        aliases: &["a"],
        label: "Sprint / Handbrake (A)",
        about: "Xbox A: sprint on foot, handbrake in vehicles, confirm in menus.",
        default_text: "Shift",
    },
    ControlMeta {
        key: "jump",
        aliases: &["x"],
        label: "Jump / Melee (X)",
        about: "Xbox X: jump/climb/melee on foot, switch weapon in vehicles.",
        default_text: "Space",
    },
    ControlMeta {
        key: "reload",
        aliases: &["b"],
        label: "Reload / Cancel (B)",
        about: "Xbox B: reload weapon, melee/cancel, back in menus.",
        default_text: "R",
    },
    ControlMeta {
        key: "enter_vehicle",
        aliases: &["y"],
        label: "Enter / Hijack (Y)",
        about: "Xbox Y: enter, hijack, or exit vehicles.",
        default_text: "F",
    },
    ControlMeta {
        key: "interact",
        aliases: &[],
        label: "Interact (D-pad Right)",
        about: "Context interact action (also drives D-pad Right).",
        default_text: "E",
    },
    ControlMeta {
        key: "weapon_wheel",
        aliases: &["lb"],
        label: "Weapon wheel (LB)",
        about: "Left bumper: hold to open the weapon/item wheel.",
        default_text: "Tab",
    },
    ControlMeta {
        key: "cover",
        aliases: &["rb"],
        label: "Cover / Car fire (RB)",
        about: "Right bumper: take cover on foot, fire weapon from vehicle.",
        default_text: "Q",
    },
    ControlMeta {
        key: "crouch",
        aliases: &["ls"],
        label: "Crouch / Horn (LS)",
        about: "Left stick click: crouch/stealth on foot, horn in vehicles.",
        default_text: "Ctrl",
    },
    ControlMeta {
        key: "look_behind",
        aliases: &["rs"],
        label: "Look behind (RS)",
        about: "Right stick click: look behind you (MMB also triggers RS).",
        default_text: "C",
    },
    ControlMeta {
        key: "focus",
        aliases: &[],
        label: "Focus / Special (LS+RS)",
        about: "Presses LS + RS together in one button (CapsLock, Mouse4, Mouse5, or any key).",
        default_text: "CapsLock",
    },
    ControlMeta {
        key: "menu",
        aliases: &["start"],
        label: "Pause / Menu (Start)",
        about: "Open the pause menu.",
        default_text: "Esc",
    },
    ControlMeta {
        key: "view",
        aliases: &["back", "select"],
        label: "Camera / View (Back)",
        about: "Cycle camera distance or view mode.",
        default_text: "V",
    },
    ControlMeta {
        key: "dpad_up",
        aliases: &["dpadup"],
        label: "D-pad Up (Phone)",
        about: "D-pad Up: phone / menu up.",
        default_text: "Up",
    },
    ControlMeta {
        key: "dpad_down",
        aliases: &["dpaddown"],
        label: "D-pad Down",
        about: "D-pad Down: character switch / menu down.",
        default_text: "Down",
    },
    ControlMeta {
        key: "dpad_left",
        aliases: &["dpadleft"],
        label: "D-pad Left",
        about: "D-pad Left: context action / menu left.",
        default_text: "Left",
    },
    ControlMeta {
        key: "dpad_right",
        aliases: &["dpadright"],
        label: "D-pad Right",
        about: "D-pad Right: interact / menu right.",
        default_text: "Right",
    },
    ControlMeta {
        key: "shoot_key",
        aliases: &["rt"],
        label: "Shoot fallback (RT)",
        about: "Keyboard fallback for Right Trigger (LMB always fires/accelerates).",
        default_text: "X",
    },
    ControlMeta {
        key: "aim_key",
        aliases: &["lt"],
        label: "Aim fallback (LT)",
        about: "Keyboard fallback for Left Trigger (RMB always aims/brakes).",
        default_text: "Z",
    },
    ControlMeta {
        key: "handbrake",
        aliases: &[],
        label: "Driving handbrake (A)",
        about: "Vehicle handbrake when keyboard_driving=1 (yields to X in Cinematic Camera for Auto Drive).",
        default_text: "Space",
    },
    ControlMeta {
        key: "right_stick_mouse",
        aliases: &["rightstickmouse"],
        label: "Mouse -> Right stick",
        about: "Hold under LARP_MOUSE_CAMERA=direct to steer the 360-degree Right Stick with mouse (minigames).",
        default_text: "Alt",
    },
    ControlMeta {
        key: "walk",
        aliases: &[],
        label: "Walk (hold)",
        about: "Hold to walk slowly: the left stick is shortened to walk_scale (LARP_WALK_SCALE, 0.4). Unbound unless set here or by LARP_WALK_KEY.",
        default_text: "none",
    },
    ControlMeta {
        key: "horn",
        aliases: &[],
        label: "Horn (in vehicle)",
        about: "Hold to sound the horn while driving (presses LS; needs keyboard_driving). Replaces that key's on-foot action in a vehicle. Unbound by default.",
        default_text: "none",
    },
    ControlMeta {
        key: "radio_wheel",
        aliases: &[],
        label: "Radio / vehicle menu (in vehicle)",
        about: "While driving (keyboard_driving): D-pad Left, which is radio on foot and the indicator / vehicle menu at the wheel. Replaces that key's on-foot action in a vehicle. Unbound by default.",
        default_text: "none",
    },
    ControlMeta {
        key: "headlights",
        aliases: &[],
        label: "Headlights (in vehicle)",
        about: "While driving (keyboard_driving): toggles headlights (presses B; also duck if held). Replaces that key's on-foot action in a vehicle. Unbound by default.",
        default_text: "none",
    },
    ControlMeta {
        key: "left_stick_drag",
        aliases: &[],
        label: "Puzzle drag: left stick (hold)",
        about: "Hold and move the mouse: the left stick follows the mouse and stays where you leave it (slide / drag / turn puzzles). Released: centered. The camera pauses meanwhile. Unbound by default (Classic PC profile: Mouse4).",
        default_text: "none",
    },
    ControlMeta {
        key: "right_stick_drag",
        aliases: &[],
        label: "Puzzle drag: right stick (hold)",
        about: "Hold and move the mouse: the right stick follows the mouse and stays where you leave it (dials, lock picks, rotate puzzles). Released: centered. The camera pauses meanwhile. Unbound by default (Classic PC profile: Mouse5).",
        default_text: "none",
    },
    ControlMeta {
        key: "flight_throttle_up",
        aliases: &[],
        label: "Aircraft: throttle up / climb",
        about: "Pilot seat only: plane throttle, helicopter climb (Right Trigger). Replaces the key's normal action while flying. Unbound by default (Classic PC profile: Num+).",
        default_text: "none",
    },
    ControlMeta {
        key: "flight_throttle_down",
        aliases: &[],
        label: "Aircraft: throttle down / descend",
        about: "Pilot seat only: plane brake / reverse, helicopter descend (Left Trigger). Unbound by default (Classic PC profile: Num-).",
        default_text: "none",
    },
    ControlMeta {
        key: "flight_yaw_left",
        aliases: &[],
        label: "Aircraft: yaw left (X)",
        about: "Pilot seat only: yaw / rudder left (sends X, the game's aircraft scheme). Unbound by default (Classic PC profile: Q, Num7).",
        default_text: "none",
    },
    ControlMeta {
        key: "flight_yaw_right",
        aliases: &[],
        label: "Aircraft: yaw right (B)",
        about: "Pilot seat only: yaw / rudder right (sends B, the game's aircraft scheme). Unbound by default (Classic PC profile: E, Num9).",
        default_text: "none",
    },
    ControlMeta {
        key: "flight_pitch_down",
        aliases: &[],
        label: "Aircraft: pitch forward (nose down)",
        about: "Pilot seat only: left stick forward. Unbound by default (Classic PC profile: W, Num8).",
        default_text: "none",
    },
    ControlMeta {
        key: "flight_pitch_up",
        aliases: &[],
        label: "Aircraft: pitch back (nose up)",
        about: "Pilot seat only: left stick back (lift off / climb). Unbound by default (Classic PC profile: S, Num5).",
        default_text: "none",
    },
    ControlMeta {
        key: "flight_roll_left",
        aliases: &[],
        label: "Aircraft: roll left",
        about: "Pilot seat only: left stick left. Unbound by default (Classic PC profile: A, Num4).",
        default_text: "none",
    },
    ControlMeta {
        key: "flight_roll_right",
        aliases: &[],
        label: "Aircraft: roll right",
        about: "Pilot seat only: left stick right. Unbound by default (Classic PC profile: D, Num6).",
        default_text: "none",
    },
    ControlMeta {
        key: "flight_fire",
        aliases: &[],
        label: "Aircraft: fire (RB)",
        about: "Pilot seat only: fire the aircraft's weapons (sends RB, the game's aircraft scheme). Unbound by default (Classic PC profile: Space, Num0).",
        default_text: "none",
    },
    ControlMeta {
        key: "flight_gear",
        aliases: &[],
        label: "Aircraft: landing gear (L3)",
        about: "Pilot seat only: landing gear (sends Left Stick click). Unbound by default (Classic PC profile: G).",
        default_text: "none",
    },
    ControlMeta { key: "confirm", aliases: &[], label: "Confirm (A)", about: "Confirm / accept in menus.", default_text: "Enter" },
    ControlMeta { key: "cancel", aliases: &[], label: "Cancel (B)", about: "Cancel / go back in menus.", default_text: "Backspace" },
    ControlMeta { key: "pause", aliases: &[], label: "Pause (Start)", about: "Open the pause menu.", default_text: "P" },
    ControlMeta { key: "map", aliases: &[], label: "Map (Start)", about: "Open the game menu / map shortcut.", default_text: "M" },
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
fn decode_controls(bytes: &[u8]) -> String {
    let utf16 = |rest: &[u8], word: fn([u8; 2]) -> u16| {
        let words = rest.chunks_exact(2).map(|c| word([c[0], c[1]]));
        char::decode_utf16(words)
            .map(|c| c.unwrap_or('\u{FFFD}'))
            .collect()
    };
    match bytes {
        [0xFF, 0xFE, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, u16::from_be_bytes),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}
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
            out_lines.push("# Mouse & Keyboard controls for larp (editable live via F10 -> Controls)".to_owned());
        }
        out_lines.push(format!("{key} = {value}"));
    }
    let mut joined = out_lines.join(eol);
    joined.push_str(eol);
    joined
}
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

#[derive(Serialize)]
pub(super) struct Binding {aim_sensitivity:f32,camera_recenter:bool,camera_recenter_delay:f32,keyboard_driving:bool,profile:String,key:&'static str,label:&'static str,description:&'static str,binding:String,default_binding:String}
fn text_at(root:&Path)->Reply<String>{
    for name in ["controls.ini","data/7952987A/controls.ini","bin/controls.ini"] {
        let p=super::updater::checked(root,name)?;
        match fs::read(&p){Ok(b)=>return Ok(decode_controls(&b)),Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},Err(e)=>return Err(err(e))}
    }
    Ok(String::new())
}
fn names(raw:&str)->Option<String>{
    if raw.eq_ignore_ascii_case("none")||raw.eq_ignore_ascii_case("unbound"){return Some("Unbound".into())}
    let names:Vec<_>=raw.split(',').filter_map(|s|parse_vk(s).map(vk_name)).collect();
    if names.is_empty(){None}else{Some(names.join(", "))}
}
fn filled(text:&str)->(String,HashMap<String,String>){
    let mut text=text.to_owned();let mut map=parse_ini_text(&text);
    if map.get("profile").is_some_and(|p|p.eq_ignore_ascii_case("classic")){
        for &(k,v) in CLASSIC_PRESET {
            if !map.contains_key(k)&&!CONTROLS.iter().find(|m|m.key==k).is_some_and(|m|m.aliases.iter().any(|a|map.contains_key(*a))){
                text=upsert_ini_key(&text,k,&[],v);map.insert(k.into(),v.into());
            }
        }
    }
    if !map.contains_key("keyboard_driving") {
        let v=if keyboard_driving(&map){"1"}else{"0"};
        text=upsert_ini_key(&text,"keyboard_driving",&[],v);
        map.insert("keyboard_driving".into(),v.into());
    }
    (text,map)
}
fn active_profile(map:&HashMap<String,String>)->&str {
    match map.get("profile").map(String::as_str) {
        Some("classic")=>"classic",Some("modern"|"default")=>"modern",Some("custom")=>"custom",
        _=>if CONTROLS.iter().any(|m|map.contains_key(m.key)||m.aliases.iter().any(|a|map.contains_key(*a))){"custom"}else{"modern"}
    }
}
fn camera_recenter(map:&HashMap<String,String>)->bool {
    !map.get("vehicle_auto_center").is_some_and(|v|matches!(v.to_ascii_lowercase().as_str(),"0"|"off"|"false"|"no"))
}
fn camera_recenter_delay(map:&HashMap<String,String>)->f32 {
    map.get("vehicle_auto_center_delay").and_then(|v|v.parse::<f32>().ok()).filter(|v|v.is_finite()).unwrap_or(1.5).clamp(0.0,10.0)
}
/// The mouse speed while a gun is aimed on foot, times the usual one. Both engines read it.
fn aim_sensitivity(map:&HashMap<String,String>)->f32 {
    map.get("ads_sensitivity").and_then(|v|v.parse::<f32>().ok()).filter(|v|v.is_finite()).unwrap_or(1.0).clamp(0.1,2.0)
}
fn keyboard_driving(map:&HashMap<String,String>)->bool {
    map.get("keyboard_driving").map(|v|matches!(v.to_ascii_lowercase().as_str(),"1"|"true"|"on"))
        .unwrap_or_else(||active_profile(map)=="classic")
}
fn classic_value(m:&ControlMeta)->&'static str {CLASSIC_PRESET.iter().find(|(k,_)|*k==m.key).map(|(_,v)|*v).unwrap_or(m.default_text)}
fn switch_profile(text:&str,target:&str,reset:bool)->String {
    let mut text=text.to_owned();let map=parse_ini_text(&text);
    let current=active_profile(&map);
    if target=="classic" {text=upsert_ini_key(&text,"keyboard_driving",&[],"1");}
    if current==target&&!reset{return text;}
    if current=="custom"&&!reset {
        for m in CONTROLS {
            let value=std::iter::once(m.key).chain(m.aliases.iter().copied()).find_map(|k|map.get(k)).map(String::as_str).unwrap_or(m.default_text);
            text=upsert_ini_key(&text,&format!("void_custom_{}",m.key),&[],value);
        }
    }
    for m in CONTROLS {
        let backup=format!("void_custom_{}",m.key);
        let value=match target {"modern"=>m.default_text,"classic"=>classic_value(m),_=>if reset{classic_value(m)}else{map.get(&backup).map(String::as_str).unwrap_or_else(||classic_value(m))}};
        text=upsert_ini_key(&text,m.key,m.aliases,value);
        if target=="custom" {text=upsert_ini_key(&text,&backup,&[],value);}
    }
    upsert_ini_key(&text,"profile",&[],target)
}
fn rows(text:&str)->Vec<Binding>{
    let (_,map)=filled(text);
    CONTROLS.iter().map(|m|{
        let shown=std::iter::once(m.key).chain(m.aliases.iter().copied()).find_map(|k|map.get(k))
            .and_then(|v|names(v)).unwrap_or_else(||names(m.default_text).unwrap_or_else(||m.default_text.into()));
        Binding{aim_sensitivity:aim_sensitivity(&map),camera_recenter:camera_recenter(&map),camera_recenter_delay:camera_recenter_delay(&map),keyboard_driving:keyboard_driving(&map),profile:active_profile(&map).to_owned(),key:m.key,label:m.label,description:m.about,binding:shown,default_binding:names(m.default_text).unwrap_or_else(||m.default_text.into())}
    }).collect()
}
#[tauri::command]
pub(super) fn controls_list(state:State<Launcher>)->Reply<Vec<Binding>>{
    Ok(rows(&text_at(&state.root)?))
}
#[tauri::command]
pub(super) fn controls_edit(state:State<Launcher>,key:String,action:String,vk:Option<u8>)->Reply<Vec<Binding>>{
    let _operation=state.operation.lock().map_err(err)?;
    let mut child=state.child.lock().map_err(err)?;
    if let Some(p)=child.as_mut(){if p.try_wait().map_err(err)?.is_none(){return Err("Stop the game before editing controls".into())}}
    super::updater::no_running()?;
    let (mut text,_)=filled(&text_at(&state.root)?);
    if action=="camera-recenter" {
        if !matches!(key.as_str(),"0"|"1"){return Err("Invalid camera recenter setting".into())}
        text=upsert_ini_key(&text,"vehicle_auto_center",&[],if key=="1"{"auto"}else{"0"});
    }else if action=="camera-recenter-delay" {
        let delay=key.parse::<f32>().ok().filter(|v|v.is_finite() && (0.0..=10.0).contains(v)).ok_or("Invalid camera recenter delay")?;
        text=upsert_ini_key(&text,"vehicle_auto_center_delay",&[],&format!("{:.1}",(delay*2.0).round()/2.0));
    }else if action=="aim-sensitivity" {
        let speed=key.parse::<f32>().ok().filter(|v|v.is_finite() && (0.1..=2.0).contains(v)).ok_or("Invalid aim sensitivity")?;
        text=upsert_ini_key(&text,"ads_sensitivity",&[],&format!("{speed:.2}"));
    }else if action=="keyboard-driving" {
        if !matches!(key.as_str(),"0"|"1"){return Err("Invalid keyboard driving setting".into())}
        text=upsert_ini_key(&text,"keyboard_driving",&[],&key);
    }else if action=="profile" {
        if !matches!(key.as_str(),"modern"|"classic"|"custom"){return Err("Unknown profile".into())}
        text=switch_profile(&text,&key,false);
    }else if action=="reset-all" {
        text=switch_profile(&text,"custom",true);
    }else{
        text=switch_profile(&text,"custom",false);
        let m=CONTROLS.iter().find(|m|m.key==key).ok_or("Unknown control")?;
        let value=match action.as_str(){
            "reset"=>classic_value(m).to_owned(),
            "clear"=>"none".into(),
            "bind"=>{
                let v=normalize_rebind_vk(vk.ok_or("Missing key")?);
                if !matches!(v,0x04..=0x06|0x08..=0x14|0x20..=0x28|0x2D|0x30..=0x39|0x41..=0x5A|0x60..=0x6B|0x6D..=0x6F|0x70..=0x75|0x77|0x7A..=0x7B|0xBA..=0xC0|0xDB..=0xDE){return Err("Unsupported or reserved key".into())}
                vk_name(v)
            }
            _=>return Err("Unknown edit action".into())
        };
        text=upsert_ini_key(&text,m.key,m.aliases,&value);
        text=upsert_ini_key(&text,&format!("void_custom_{}",m.key),&[],&value);
    }
    let dst=super::updater::checked(&state.root,"controls.ini")?;
    let mut tmp=tempfile::NamedTempFile::new_in(&state.root).map_err(err)?;
    use std::io::Write;
    tmp.write_all(text.as_bytes()).map_err(err)?;tmp.as_file().sync_all().map_err(err)?;
    tmp.persist(&dst).map_err(err)?;
    Ok(rows(&text))
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn metadata_and_aliases(){assert_eq!(CONTROLS.len(),44);let text=upsert_ini_key("# keep\nsensitivity = 2\nA = Shift\nsprint = Q\n","sprint",&["a"],"F");let r=rows(&text);assert_eq!(r.iter().find(|r|r.key=="sprint").unwrap().binding,"F");assert!(text.contains("sensitivity = 2"));assert!(!text.contains("A = Shift"));}
 #[test]fn keyboard_driving_setting(){let (text,map)=filled("profile = classic\n");assert!(keyboard_driving(&map));assert!(text.contains("keyboard_driving = 1"));let (_,map)=filled("profile = classic\nkeyboard_driving = 0\n");assert!(!keyboard_driving(&map));assert!(keyboard_driving(&parse_ini_text(&switch_profile("profile = modern\n","classic",false))));}
 #[test]fn camera_options(){let m=parse_ini_text("vehicle_auto_center = 0\nvehicle_auto_center_delay = 3.5\n");assert!(!camera_recenter(&m));assert_eq!(camera_recenter_delay(&m),3.5);assert_eq!(camera_recenter_delay(&HashMap::new()),1.5);}
 #[test]fn aim_speed(){assert_eq!(["","ads_sensitivity = 0.65\n","ads_sensitivity = 7\n","ads_sensitivity = x\n"].map(|t|aim_sensitivity(&parse_ini_text(t))),[1.0,0.65,2.0,1.0]);}
 #[test]fn mouse_and_keys(){assert_eq!(vk_name(parse_vk("MOUSE4").unwrap()),"Mouse4");assert_eq!(normalize_rebind_vk(0xA1),0x10);assert_eq!(names("none").as_deref(),Some("Unbound"));}
}
