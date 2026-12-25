//! The settings menu's new look, as Darner's F1 menu draws it: the whole
//! picture in a plum gradient, the tabs along the top, the rows of the tab
//! on the left and what the row picked does on the right. The rows, their
//! values and what changing them does are the menu's (`super::menu`); this
//! file says which tab and section a row is in and how it all looks.
//!
//! Painted on the processor with GDI (Bahnschrift and Verdana) into a
//! picture the size of the output only when something changes, and blended
//! over the game by each pixel's alpha (`larp_gpu::overlay`): the
//! background 20% see-through, the text and the controls solid. The layout
//! is that of a 1920 x 1080 reference, scaled and kept in a 16:9 area in
//! the middle. M switches to the classic panel; if the picture cannot be
//! painted the classic panel is shown instead.

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::Arc;



use super::State;
use super::menu::{self, BACK, CONFIRM, DOWN, LEFT, NEXT_PAGE, PREV_PAGE, RESET, RESET_ALL, RIGHT, UP};

/// Where the cursor is in the new look.
#[derive(Default)]
pub(super) struct Place {
    tab: usize,
    /// Per tab: the row picked (an index into the tab's rows).
    row: Vec<usize>,
    /// Asking whether to reset the tab's options to their defaults.
    ask_reset: bool,
    /// Choosing a value of the row from its list (Enter opened it): the
    /// value the cursor is on.
    pub(super) choosing: Option<usize>,
    /// The last input came from a pad: its buttons are shown at the foot.
    pub(super) pad: bool,
}

/// A row of a tab: an option (an index into the state's) or the menu's style.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Item {
    Batch(usize),
}

struct Section {
    title: &'static str,
    items: Vec<Item>,
}

struct Tab {
    name: &'static str,
    sections: Vec<Section>,
}

/// The tabs with the options there are, every option in one of them.
// VOID batch controls; live application only through supported rendering APIs.
pub(super) struct BatchField {
    pub(super) key: &'static str,
    pub(super) label: &'static str,
    pub(super) choices: &'static [&'static str],
    pub(super) default: usize,
    pub(super) switch: bool,
    pub(super) optional: bool,
    pub(super) description: &'static str,
}
/// One of the game's own options (`options.rs`), with a name for each choice, the Classic engine's key for it (none: it has no such option) and its
/// place in the menu.
pub(super) struct Extra {
    pub(super) field: BatchField,
    pub(super) names: &'static [&'static str],
    /// Its choices are steps from less to more: the launcher and this menu show a slider.
    pub(super) slider: bool,
    pub(super) classic: &'static str,
    pub(super) tab: &'static str,
    pub(super) section: &'static str,
}
use super::extras;
use super::options::EXTRA;
/// The places of the options in `EXTRA`, behind those of `BATCH`.
const EXTRA_FIRST: usize = 1000;
/// The Controls tab's place among the tabs.
const CONTROLS_TAB: usize = 4;
fn is_extra(i: usize) -> bool { i >= EXTRA_FIRST }
fn is_control(i: usize) -> bool { (CONTROL_FIRST..BATCH.len()).contains(&i) }
fn field(i: usize) -> &'static BatchField { if is_extra(i) { &EXTRA[i - EXTRA_FIRST].field } else { &BATCH[i] } }
/// VOID's settings and the game's own options, each with the value chosen for it.
fn read(s: &State) -> std::collections::BTreeMap<String, String> {
    let mut map = batch_read();
    map.extend(EXTRA.iter().zip(extras::values(s)).map(|(e, value)| (e.field.key.to_owned(), value)));
    map
}
fn live(s: &State, i: usize) -> bool { if is_extra(i) { extras::live(s, i - EXTRA_FIRST) } else { batch_live(i) } }
/// Whether this engine has it at all.
fn here(s: &State, i: usize) -> bool { if is_extra(i) { extras::here(s, i - EXTRA_FIRST) } else { true } }
/// What counts in this session; for an option this engine has not: what is chosen.
fn running(s: &State, i: usize, chosen: &str) -> String {
    if is_extra(i) { extras::running(s, i - EXTRA_FIRST).unwrap_or_else(|| chosen.to_owned()) } else { batch_running(i) }
}
use crate::modules::gameinput::mouse as void_controls;
const REFLEX_FIELD: usize = 23;
const CONTROL_FIRST: usize = 24;
const BATCH: &[BatchField] = &[
    BatchField { key: "profile", label: "Console profile", choices: &["series-s", "series-x"], default: 1, switch: false, optional: false, description: "Selects the console hardware profile." },
    BatchField { key: "LARP_RESOLUTION", label: "Resolution", choices: &["1280x720", "1920x1080", "2560x1440", "3840x2160"], default: 2, switch: false, optional: false, description: "Final displayed resolution." },
    BatchField { key: "LARP_DISPLAY_MODE", label: "Display mode", choices: &["borderless", "windowed"], default: 0, switch: false, optional: false, description: "Controls the game window style." },
    BatchField { key: "LARP_FRAME_RATE", label: "FPS cap", choices: &["30", "60", "unlimited"], default: 2, switch: false, optional: false, description: "Limits the requested game frame rate." },
    BatchField { key: "LARP_SKIP_INTRO", label: "Skip intro", choices: &["0", "1"], default: 1, switch: true, optional: false, description: "Skips introductory movies." },
    BatchField { key: "LARP_UPSCALER", label: "Upscaler", choices: &["dlss", "fsr", "dittosr", "off"], default: 0, switch: false, optional: false, description: "Reconstructs the image from fewer pixels." },
    BatchField { key: "LARP_UPSCALER_SCALE", label: "Upscaler mode", choices: &["quality", "balanced", "performance", "ultra performance", "ultra quality", "native"], default: 0, switch: false, optional: false, description: "Changes internal render resolution and GPU load." },
    BatchField { key: "LARP_DLSS_PRESET", label: "DLSS preset", choices: &["J", "K", "L", "M"], default: 2, switch: false, optional: false, description: "Selects the reconstruction model, independently of render scale." },
    BatchField { key: "LARP_FG_BACKEND", label: "Frame generation backend", choices: &["streamline"], default: 0, switch: false, optional: false, description: "Selects the DLSS frame-generation integration, not the multiplier." },
    BatchField { key: "LARP_FG_CAMERA", label: "Projection camera fallback", choices: &["0", "1"], default: 0, switch: true, optional: true, description: "Optional projection-based camera fallback for generated frames." },
    BatchField { key: "LARP_SUBRENDER_WORKERS", label: "Subrender workers", choices: &["5", "6", "7", "8"], default: 3, switch: false, optional: false, description: "CPU workers recording render commands. Baseline: 8." },
    BatchField { key: "LARP_RAM_PRIORITY", label: "RAM priority", choices: &["0"], default: 0, switch: false, optional: false, description: "Batch RAM priority override (0 only)." },
    BatchField { key: "LARP_GPU_DETILE", label: "GPU detile", choices: &["0", "1"], default: 0, switch: true, optional: false, description: "Converts tiled textures on the GPU." },
    BatchField { key: "LARP_INPLACE", label: "In-place copies", choices: &["0", "1"], default: 0, switch: true, optional: false, description: "Enables in-place copies to reduce intermediates." },
    BatchField { key: "LARP_HEAP_AHEAD", label: "Heap Ahead", choices: &["0", "1"], default: 0, switch: true, optional: false, description: "Prepares the view heap before rendering. Baseline: Off." },
    BatchField { key: "LARP_RECOMP", label: "Recompilation", choices: &["0", "1"], default: 0, switch: true, optional: false, description: "Controls the batch recompilation override." },
    BatchField { key: "LARP_DESCRIPTOR_STRIPES", label: "Descriptor stripes", choices: &["0", "1"], default: 0, switch: true, optional: true, description: "Optional descriptor processing partition override." },
    BatchField { key: "LARP_COPY_MEMO", label: "Copy memoization", choices: &["0", "1"], default: 0, switch: true, optional: true, description: "Optional reuse of copy calculations." },
    BatchField { key: "LARP_TEXTURE_AT_CACHE", label: "Texture AT cache", choices: &["0", "1"], default: 0, switch: true, optional: true, description: "Optional texture address-translation cache." },
    BatchField { key: "LARP_WAIT_SPIN_US", label: "Wait spin (50 us)", choices: &["0", "1"], default: 0, switch: true, optional: true, description: "Optionally spin for 50 µs before sleeping." },
    BatchField { key: "LARP_MFG_UNLOCKER", label: "Use MFG Unlocker", choices: &["0", "1"], default: 0, switch: true, optional: false, description: "Experimental external frame generation. Restart required." },
    BatchField { key: "LARP_FRAME_GENERATOR", label: "Frame generator", choices: &["off", "dlss", "fsr", "mvfg", "ditto"], default: 3, switch: false, optional: false, description: "Off disables frame generation; choose a technology to enable a multiplier." },
    BatchField { key: "LARP_FRAME_GENERATION", label: "Frame generation multiplier", choices: &["off", "2x", "3x", "4x", "5x", "6x"], default: 1, switch: false, optional: false, description: "Requested total frames per native frame; hardware may limit this." },
    BatchField { key: "LARP_REFLEX", label: "NVIDIA Reflex", choices: &["off", "on", "boost"], default: 1, switch: false, optional: false, description: "Reduce input latency. Boost requests higher GPU clocks and enables pre-tick sleep during Play. Power use may increase." },
    BatchField { key: "move_up", label: "Move forward / Gas", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Move forward on foot, or accelerate in a vehicle." },
    BatchField { key: "move_down", label: "Move backward / Brake", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Move backward on foot, or brake/reverse in a vehicle." },
    BatchField { key: "move_left", label: "Move left / Steer left", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Strafe left on foot, or steer left in a vehicle." },
    BatchField { key: "move_right", label: "Move right / Steer right", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Strafe right on foot, or steer right in a vehicle." },
    BatchField { key: "sprint", label: "Sprint / Handbrake (A)", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Xbox A: sprint on foot, handbrake in vehicles, confirm in menus." },
    BatchField { key: "jump", label: "Jump / Melee (X)", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Xbox X: jump/climb/melee on foot, switch weapon in vehicles." },
    BatchField { key: "reload", label: "Reload / Cancel (B)", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Xbox B: reload weapon, melee/cancel, back in menus." },
    BatchField { key: "enter_vehicle", label: "Enter / Hijack (Y)", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Xbox Y: enter, hijack, or exit vehicles." },
    BatchField { key: "interact", label: "Interact (D-pad Right)", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Context interact action (also drives D-pad Right)." },
    BatchField { key: "weapon_wheel", label: "Weapon wheel (LB)", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Left bumper: hold to open the weapon/item wheel." },
    BatchField { key: "cover", label: "Cover / Car fire (RB)", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Right bumper: take cover on foot, fire weapon from vehicle." },
    BatchField { key: "crouch", label: "Crouch / Horn (LS)", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Left stick click: crouch/stealth on foot, horn in vehicles." },
    BatchField { key: "look_behind", label: "Look behind (RS)", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Right stick click: look behind you (MMB also triggers RS)." },
    BatchField { key: "focus", label: "Focus / Special (LS+RS)", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Presses LS + RS together in one button (CapsLock, Mouse4, Mouse5, or any key)." },
    BatchField { key: "menu", label: "Pause / Menu (Start)", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Open the pause menu." },
    BatchField { key: "view", label: "Camera / View (Back)", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Cycle camera distance or view mode." },
    BatchField { key: "dpad_up", label: "D-pad Up (Phone)", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "D-pad Up: phone / menu up." },
    BatchField { key: "dpad_down", label: "D-pad Down", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "D-pad Down: character switch / menu down." },
    BatchField { key: "dpad_left", label: "D-pad Left", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "D-pad Left: context action / menu left." },
    BatchField { key: "dpad_right", label: "D-pad Right", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "D-pad Right: interact / menu right." },
    BatchField { key: "shoot_key", label: "Shoot fallback (RT)", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Keyboard fallback for Right Trigger (LMB always fires/accelerates)." },
    BatchField { key: "aim_key", label: "Aim fallback (LT)", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Keyboard fallback for Left Trigger (RMB always aims/brakes)." },
    BatchField { key: "handbrake", label: "Driving handbrake (A)", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Vehicle handbrake when keyboard_driving=1 (yields to X in Cinematic Camera for Auto Drive)." },
    BatchField { key: "right_stick_mouse", label: "Mouse -> Right stick", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Hold under LARP_MOUSE_CAMERA=direct to steer the 360-degree Right Stick with mouse (minigames)." },
    BatchField { key: "walk", label: "Walk (hold)", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Hold to walk slowly: the left stick is shortened to walk_scale (LARP_WALK_SCALE, 0.4). Unbound unless set here or by LARP_WALK_KEY." },
    BatchField { key: "horn", label: "Horn (in vehicle)", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Hold to sound the horn while driving (presses LS; needs keyboard_driving). Replaces that key's on-foot action in a vehicle. Unbound by default." },
    BatchField { key: "radio_wheel", label: "Radio / vehicle menu (in vehicle)", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "While driving (keyboard_driving): D-pad Left, which is radio on foot and the indicator / vehicle menu at the wheel. Replaces that key's on-foot action in a vehicle. Unbound by default." },
    BatchField { key: "headlights", label: "Headlights (in vehicle)", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "While driving (keyboard_driving): toggles headlights (presses B; also duck if held). Replaces that key's on-foot action in a vehicle. Unbound by default." },
    BatchField { key: "left_stick_drag", label: "Puzzle drag: left stick (hold)", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Hold and move the mouse: the left stick follows the mouse and stays where you leave it (slide / drag / turn puzzles). Released: centered. The camera pauses meanwhile. Unbound by default (Classic PC profile: Mouse4)." },
    BatchField { key: "right_stick_drag", label: "Puzzle drag: right stick (hold)", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Hold and move the mouse: the right stick follows the mouse and stays where you leave it (dials, lock picks, rotate puzzles). Released: centered. The camera pauses meanwhile. Unbound by default (Classic PC profile: Mouse5)." },
    BatchField { key: "flight_throttle_up", label: "Aircraft: throttle up / climb", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Pilot seat only: plane throttle, helicopter climb (Right Trigger). Replaces the key's normal action while flying. Unbound by default (Classic PC profile: Num+)." },
    BatchField { key: "flight_throttle_down", label: "Aircraft: throttle down / descend", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Pilot seat only: plane brake / reverse, helicopter descend (Left Trigger). Unbound by default (Classic PC profile: Num-)." },
    BatchField { key: "flight_yaw_left", label: "Aircraft: yaw left (X)", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Pilot seat only: yaw / rudder left (sends X, the game's aircraft scheme). Unbound by default (Classic PC profile: Q, Num7)." },
    BatchField { key: "flight_yaw_right", label: "Aircraft: yaw right (B)", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Pilot seat only: yaw / rudder right (sends B, the game's aircraft scheme). Unbound by default (Classic PC profile: E, Num9)." },
    BatchField { key: "flight_pitch_down", label: "Aircraft: pitch forward (nose down)", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Pilot seat only: left stick forward. Unbound by default (Classic PC profile: W, Num8)." },
    BatchField { key: "flight_pitch_up", label: "Aircraft: pitch back (nose up)", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Pilot seat only: left stick back (lift off / climb). Unbound by default (Classic PC profile: S, Num5)." },
    BatchField { key: "flight_roll_left", label: "Aircraft: roll left", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Pilot seat only: left stick left. Unbound by default (Classic PC profile: A, Num4)." },
    BatchField { key: "flight_roll_right", label: "Aircraft: roll right", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Pilot seat only: left stick right. Unbound by default (Classic PC profile: D, Num6)." },
    BatchField { key: "flight_fire", label: "Aircraft: fire (RB)", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Pilot seat only: fire the aircraft's weapons (sends RB, the game's aircraft scheme). Unbound by default (Classic PC profile: Space, Num0)." },
    BatchField { key: "flight_gear", label: "Aircraft: landing gear (L3)", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Pilot seat only: landing gear (sends Left Stick click). Unbound by default (Classic PC profile: G)." },
    BatchField { key: "confirm", label: "Confirm (A)", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Confirm / accept in menus." },
    BatchField { key: "cancel", label: "Cancel (B)", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Cancel / go back in menus." },
    BatchField { key: "pause", label: "Pause (Start)", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Open the pause menu." },
    BatchField { key: "map", label: "Map (Start)", choices: &["rebind", "default"], default: 0, switch: false, optional: false, description: "Open the game menu / map shortcut." },
];
fn batch_path() -> Option<std::path::PathBuf> {
    std::env::var_os("VOID_LAUNCH_INI").map(std::path::PathBuf::from)
}
fn batch_scale(v:&str)->Option<f64> { Some(match v {"quality"=>2.0/3.0,"balanced"=>0.58,"performance"=>0.5,"ultra performance"=>1.0/3.0,"native"=>1.0,"ultra quality"=>0.77,_=>return None}) }
fn batch_scale_name(v:f32)->Option<&'static str> { ["quality","balanced","performance","ultra performance","native","ultra quality"].into_iter().find(|n|batch_scale(n).is_some_and(|r|(v-r as f32).abs()<0.001)) }
fn batch_live(i:usize)->bool { if i>=CONTROL_FIRST{return true;} match i {5=>larp_gpu::dlss::void_can_live(),6=>larp_gpu::dlss::void_can_live()&&larp_gpu::dlss::void_upscaler()!=Some("off"),7=>larp_gpu::dlss::void_can_preset(),21|22|REFLEX_FIELD=>true,_=>false} }
fn batch_apply(i:usize,v:&str)->bool {
    match i { 5=>larp_gpu::dlss::void_live_upscaler(v),6=>batch_scale(v).is_some_and(larp_gpu::dlss::void_live_scale),7=>larp_gpu::dlss::void_live_preset(match v {"J"=>10,"K"=>11,"L"=>12,"M"=>13,_=>0}),
        REFLEX_FIELD=>{
            use larp_gpu::reflex::{self,Mode};
            reflex::set(match v {"off"=>Mode::Off,"on"=>Mode::On,"boost"=>Mode::Boost,_=>return false});
            true
        },
        21=>{if v=="off"{let _=larp_gpu::dlssfg::ask(0);return true;}let n=match v {"dlss"=>1,"fsr"=>2,"mvfg"=>3,"ditto"=>4,_=>return false};larp_gpu::dlssfg::ask_generator(Some(n));true},
        22=>{let n=match v {"off"=>0,"2x"=>1,"3x"=>2,"4x"=>3,"5x"=>4,"6x"=>5,_=>return false};let _=larp_gpu::dlssfg::ask(n);true},_=>false }
}
fn batch_running(i: usize) -> String {
    if i>=CONTROL_FIRST{return void_controls::format_binding(BATCH[i].key);}
    let live=match i {5=>larp_gpu::dlss::void_upscaler().map(str::to_owned),6=>larp_gpu::dlss::void_scale().and_then(batch_scale_name).map(str::to_owned),7=>larp_gpu::dlss::void_active_preset(),
        REFLEX_FIELD=>Some(larp_gpu::reflex::requested_mode().to_owned()),
        21=>larp_gpu::dlssfg::running().map(|g|match g {larp_gpu::dlssfg::Generator::Dlss=>"dlss",larp_gpu::dlssfg::Generator::Fsr=>"fsr",larp_gpu::dlssfg::Generator::Mvfg=>"mvfg",larp_gpu::dlssfg::Generator::Ditto=>"ditto"}.to_owned()),
        22=>Some(match larp_gpu::dlssfg::generated_each(){0=>"off".to_owned(),n=>format!("{}x",n+1)}),_=>None};
    if let Some(v)=live{return v;}
    let f = &BATCH[i];
    if f.key == "profile" { return if crate::console::current() == crate::console::Console::SeriesS { "series-s" } else { "series-x" }.to_owned(); }
    if f.optional { return if std::env::var_os(f.key).is_some_and(|v| !v.is_empty()) { "1" } else { "0" }.to_owned(); }
    std::env::var(f.key).unwrap_or_else(|_| f.choices[f.default].to_owned())
}
fn batch_read() -> std::collections::BTreeMap<String, String> {
    let mut map: std::collections::BTreeMap<String, String> = BATCH.iter().enumerate().take(CONTROL_FIRST).map(|(i,f)| (f.key.to_owned(), if i==21||i==22 {std::env::var(f.key).unwrap_or_else(|_|f.choices[f.default].to_owned())}else{batch_running(i)})).collect();
    if let Some(raw) = batch_path().and_then(|p| std::fs::read_to_string(p).ok()) {
        for line in raw.lines() {
            if let Some((k,v))=line.split_once('=') { if map.contains_key(k) && !v.is_empty() { map.insert(k.to_owned(), v.to_owned()); } }
        }
    }
    map
}
fn batch_choices(i: usize, map: &std::collections::BTreeMap<String, String>) -> Vec<String> {
    let f=field(i); let mut out:Vec<String>=f.choices.iter().map(|v|v.to_string()).collect();
    if let Some(v)=map.get(f.key) { if !(is_extra(i)&&f.switch) && !out.contains(v) {out.push(v.clone());} }
    if i==22 && map.get("LARP_FRAME_GENERATOR").is_some_and(|v|v=="off"){return vec!["off".to_owned()];}
    out
}
fn batch_value(i:usize,map:&std::collections::BTreeMap<String,String>)->String {
    if is_control(i){return batch_running(i);}
    let f=field(i);map.get(f.key).cloned().unwrap_or_else(||f.choices[f.default].to_owned())
}
fn batch_name(i:usize,v:&str)->String {
    if is_extra(i) {let e=&EXTRA[i-EXTRA_FIRST];return e.field.choices.iter().position(|c|*c==v).map_or(v,|at|e.names[at]).to_owned();}
    if i==REFLEX_FIELD {return match v {"boost"=>"Low Latency + Boost","on"=>"Low Latency",_=>"Off"}.to_owned();}
    if i==5&&v=="off" {return "Game's own".to_owned();}
    if BATCH[i].switch {return if v=="1" {"On"}else{"Off"}.to_owned();}
    match v {"series-s"=>"Series S".into(),"series-x"=>"Series X".into(),"dlss"=>"DLSS".into(),"fsr"=>"FSR".into(),"streamline"=>"Streamline".into(),"mvfg"=>"MVFG".into(),"ditto"|"dittosr"=>"DittoSR".into(),"off"=>"Off".into(),_=>v.to_owned()}
}
/// What the game draws at with the upscaler it has itself: two thirds of the resolution unless `scaling_mode` says another part.
fn own_size(resolution:&str,part:&str)->Option<String> {
    let numbers=|text:&str,by:char|text.split_once(by).and_then(|(a,b)|Some((a.trim().parse::<u32>().ok()?,b.trim().parse::<u32>().ok()?))).filter(|n|n.1!=0);
    let (w,h)=numbers(resolution,'x')?;let (of,whole)=numbers(part,'/').unwrap_or((2,3));
    Some(format!("{}x{}",w*of/whole,h*of/whole))
}
fn batch_label(i:usize,v:&str,map:&std::collections::BTreeMap<String,String>,details:bool)->String {
    let base=batch_name(i,v);
    if i==5&&v=="off" {
        let res=map.get("LARP_RESOLUTION").cloned().unwrap_or_else(||batch_running(1));
        return match own_size(&res,map.get("scaling_mode").map_or("",String::as_str)) {Some(drawn)=>format!("Game's own ({drawn} > {res})"),None=>base};
    }
    if i==6 {
        let res=map.get("LARP_RESOLUTION").cloned().unwrap_or_else(||batch_running(1));
        if let Some((w,h))=res.split_once('x').and_then(|(a,b)|Some((a.parse::<u32>().ok()?,b.parse::<u32>().ok()?))) {
            if let Some(r)=batch_scale(v) { let side=|n:u32| ((f64::from(n)*r/16.0+0.5).floor() as u32).min(n/16).max(1)*16;return format!("{} {}x{}",base,side(w),side(h)); }
        }
    }
    if i==7&&details {return match v {"J"=>"J - earlier DLSS 4 transformer","K"=>"K - Quality / Balanced","L"=>"L - Ultra Performance","M"=>"M - Performance",_=>v}.to_owned();}
    base
}
fn batch_write(s:&mut State,map:&std::collections::BTreeMap<String,String>)->bool {
    let result=(|| -> std::io::Result<()> {
        let p=batch_path().ok_or_else(||std::io::Error::other("Launch VOID through its launcher"))?;
        let parent=p.parent().ok_or_else(||std::io::Error::other("No settings directory"))?;
        std::fs::create_dir_all(parent)?;
        let tmp=p.with_extension("void-menu-tmp");
        let mut all=std::collections::BTreeMap::<String,String>::new();
        if let Ok(raw)=std::fs::read_to_string(&p){for line in raw.lines(){if let Some((k,v))=line.split_once('='){all.insert(k.to_owned(),v.to_owned());}}}
        all.extend(map.iter().map(|(k,v)|(k.clone(),v.clone())));
        let text:String=all.iter().map(|(k,v)|format!("{k}={v}\n")).collect();
        std::fs::write(&tmp,text)?;std::fs::rename(&tmp,&p)?;Ok(())
    })();
    match result {Ok(())=>{s.menu.note=Some("Saved. Restart from the VOID launcher to apply.".into());true},Err(e)=>{s.menu.note=Some(format!("Settings could not be saved: {e}"));false}}
}
fn batch_set(s:&mut State,i:usize,to:usize) {
    if is_extra(i) {
        let map=read(s);let Some(v)=batch_choices(i,&map).get(to).cloned() else {return};
        let done=extras::set(s,i-EXTRA_FIRST,&v);
        s.menu.note=Some(match done {Err(e)=>e,Ok(())=>if !here(s,i) {extras::SAVED_ELSEWHERE}else if live(s,i) {"Saved and applied."}else{"Saved. Applies the next time the game starts."}.to_owned()});return;
    }
    if is_control(i) {if to==0 {menu::void_begin_rebind(s,i-CONTROL_FIRST);} else {batch_reset(s,&[Item::Batch(i)]);}return;}
    let mut map=batch_read();let choices=batch_choices(i,&map);
    if let Some(v)=choices.get(to){
        if BATCH[i].key=="LARP_MFG_UNLOCKER" && v=="1" && std::env::var("VOID_MFG_INSTALLED").as_deref()!=Ok("1") {s.menu.note=Some("Install MFG Unlocker in the VOID launcher first.".into());return;}
        if i==22&&v!="off"&&map.get("LARP_FRAME_GENERATOR").is_some_and(|v|v=="off"){s.menu.note=Some("Choose a frame generator before setting a multiplier.".into());return;}
        map.insert(BATCH[i].key.to_owned(),v.clone());if i==21&&v=="off"{map.insert("LARP_FRAME_GENERATION".into(),"off".into());}if batch_write(s,&map)&&batch_apply(i,v){s.menu.note=Some("Saved. Live change requested; applies at a safe render boundary.".into());}}
}
fn batch_reset(s:&mut State,items:&[Item]) {
    if items.iter().all(|item|{let Item::Batch(i)=*item;is_control(i)}) {
        if items.len()>1 {s.menu.note=Some(match void_controls::void_reset_custom(){Ok(_)=>"Custom reset to Classic PC.".into(),Err(e)=>format!("Could not save bindings: {e}")});return;}
        let mut edit=void_controls::ControlsImport::default();edit.profile=Some(void_controls::Profile::Custom);
        for item in items {let Item::Batch(i)=*item;let meta=void_controls::CONTROLS[i-CONTROL_FIRST];if let Some(value)=void_controls::clean_binding(void_controls::void_classic_binding(meta.key)){edit.binds.push((meta.key,value));}}
        s.menu.note=Some(match void_controls::import_controls(&edit){Ok(_)=>"Default bindings restored and saved.".into(),Err(e)=>format!("Could not save bindings: {e}")});return;
    }
    let (extra,items):(Vec<Item>,Vec<Item>)=items.iter().copied().partition(|item|{let Item::Batch(i)=*item;is_extra(i)});
    let mut failed=None;for item in extra {let Item::Batch(i)=item;if let Err(e)=extras::set(s,i-EXTRA_FIRST,"default"){failed=Some(e);}}
    s.menu.note=Some(failed.unwrap_or_else(||"Defaults saved. Changes that can't apply live need a restart.".to_owned()));
    if items.is_empty() {return;}
    let items=&items[..];
    let mut map=batch_read();for item in items {let Item::Batch(i)=*item;let f=&BATCH[i];map.insert(f.key.to_owned(),f.choices[f.default].into());}
    if map.get("LARP_FRAME_GENERATOR").is_some_and(|v|v=="off"){map.insert("LARP_FRAME_GENERATION".into(),"off".into());}
    if batch_write(s,&map) {
        for item in items {let Item::Batch(i)=*item;if batch_live(i){let _=batch_apply(i,&batch_value(i,&map));}}
        s.menu.note=Some("Defaults saved. Supported upscaling and FG changes requested; other changes need restart.".into());
    }
}
static VOID_CONTROL_CONTEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static VOID_PAD_VIEW:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(true);
fn control_context()->usize {VOID_CONTROL_CONTEXT.load(std::sync::atomic::Ordering::Relaxed)}
// Log spacing allows fine adjustments at low speed and includes 1.00x.
fn mouse_slider_value(step:u8)->f32 {
    let t=(f32::from(step)-16.0)/16.0;
    if t<0.0 {(20.0f32).powf(t)} else {(10.0f32).powf(t)}
}
fn mouse_slider_fraction(value:f32)->f32 {
    let value=value.clamp(0.05,10.0);
    let t=if value<1.0 {value.ln()/20.0f32.ln()} else {value.log10()};
    (t+1.0)*0.5
}
fn control_in_context(k:&str,context:usize)->bool {
    if k.starts_with("flight_") {return context==2;}
    if ["handbrake","horn","radio_wheel","headlights"].contains(&k) {return context==1;}
    if ["left_stick_drag","right_stick_drag","right_stick_mouse"].contains(&k) {return context==3;}
    if ["menu","pause","map","confirm","cancel","view","dpad_up","dpad_down","dpad_left","dpad_right"].contains(&k) {return true;}
    context==0 || context==1 && ["move_up","move_down","move_left","move_right","enter_vehicle","look_behind","shoot_key","aim_key"].contains(&k)
}
fn tabs(_s:&State)->Vec<Tab> {
    let section=|title, ids:&[usize]| Section{title,items:ids.iter().map(|&i|Item::Batch(i)).collect()};
    // (DLSS's preset is there with DLSS alone, and the mode is nothing to the game's own upscaler.)
    let upscaling:&[usize]=match batch_value(5,&batch_read()).as_str() {"dlss"=>&[5,6,7],"off"=>&[5],_=>&[5,6]};
    // The launcher's Settings have the same tabs. The game's own options are in the order of their table.
    let own=|tab:&str|{
        let mut all:Vec<Section>=Vec::new();
        for (k,e) in EXTRA.iter().enumerate().filter(|(_,e)|e.tab==tab) {
            match all.last_mut() {Some(last) if last.title==e.section=>last.items.push(Item::Batch(EXTRA_FIRST+k)),_=>all.push(Section{title:e.section,items:vec![Item::Batch(EXTRA_FIRST+k)]})}
        }
        all
    };
    let with=|name:&'static str,first:Vec<Section>,last:Vec<Section>|Tab{name,sections:first.into_iter().chain(own(name)).chain(last).collect()};
    vec![with("Display",vec![section("Output",&[0,1,2,3])],vec![section("Startup",&[4])]),
         with("Screen Effects",vec![],vec![]),
         with("Upscaling & Frame Gen",vec![section("Upscaling",upscaling),section("Frame generation",&[21,22,8,9,20])],vec![]),
         with("Performance",vec![section("NVIDIA Reflex",&[REFLEX_FIELD])],vec![section("CPU & shaders",&[10,12])]),
         Tab{name:"Controls",sections:vec![section("Keyboard & mouse",&(CONTROL_FIRST..BATCH.len()).filter(|&i|control_in_context(BATCH[i].key,control_context())).collect::<Vec<_>>())]},
         with("Experimental",vec![section("VOID",&[11,13,14,15,16,17,18,19])],vec![])]
}


fn rows(tab: &Tab) -> Vec<Item> {
    tab.sections.iter().flat_map(|s| s.items.iter().copied()).collect()
}

fn t(key: &str) -> &str {
    larp_core::i18n::text(key)
}

/// The new look's share of a press: `act`, the actions pressed or repeating.
/// How many values a row has and the index of the one it has, in the order
/// the help lists them; none for a row whose value is not chosen here.
pub(super) fn act_on(s:&mut State,act:u32) {
    let tabs=tabs(s);let n=tabs.len();s.menu.look.row.resize(n,0);s.menu.look.tab=s.menu.look.tab.min(n-1);
    let tab=s.menu.look.tab;let list=rows(&tabs[tab]);let at=s.menu.look.row[tab].min(list.len()-1);
    let Item::Batch(i)=list[at];
    let map=read(s);let choices=batch_choices(i,&map);let count=choices.len();let value=batch_value(i,&map);let now=choices.iter().position(|v|v==&value).unwrap_or(0);
    s.menu.note=None;
    if s.menu.look.ask_reset {
        if act&CONFIRM!=0 {s.menu.look.ask_reset=false;batch_reset(s,&list);} else if act&BACK!=0 {s.menu.look.ask_reset=false;}return;
    }
    if let Some(k)=s.menu.look.choosing {
        if act&UP!=0{s.menu.look.choosing=Some((k+count-1)%count)}else if act&DOWN!=0{s.menu.look.choosing=Some((k+1)%count)}else if act&CONFIRM!=0{s.menu.look.choosing=None;batch_set(s,i,k)}else if act&BACK!=0{s.menu.look.choosing=None}return;
    }
    if act&UP!=0{s.menu.look.row[tab]=(at+list.len()-1)%list.len()}
    else if act&DOWN!=0{s.menu.look.row[tab]=(at+1)%list.len()}
    else if act&PREV_PAGE!=0{s.menu.look.tab=(tab+n-1)%n}
    else if act&NEXT_PAGE!=0{s.menu.look.tab=(tab+1)%n}
    else if act&RESET_ALL!=0{s.menu.look.ask_reset=true}
    else if act&RESET!=0{batch_reset(s,&[list[at]])}
    else if is_control(i) && act&CONFIRM!=0{batch_set(s,i,0)}
    else if is_control(i) && act&(LEFT|RIGHT)!=0{batch_set(s,i,0)}
    else if act&CONFIRM!=0 && count>2{s.menu.look.choosing=Some(now)}
    else if act&(LEFT|RIGHT|CONFIRM)!=0 && count>1{let to=if act&LEFT!=0{(now+count-1)%count}else{(now+1)%count};batch_set(s,i,to)}
    else if act&BACK!=0{menu::close(s)}
}


/// A row's control at the right of the list.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Control {
    /// Off or on, as a switch.
    Switch(bool),
    /// One of a list: the value, its place ("2 / 5") and both arrows.
    Choice,
    /// Steps from less to more, as a slider with the value beside it.
    Slider,
}

/// A line of the list as it is laid out.
#[derive(Clone)]
enum Line {
    Heading(String),
    Row { label: String, description: String, value: String, values: Vec<String>, control: Control, dim: bool, pending: bool },
}

/// What the picture shows, read from the state under its lock, so that the
/// painting (at the present) needs nothing of it.
#[derive(Clone)]
struct View {
    quick: bool,
    chinese: bool,
    title: String,
    tabs: Vec<String>,
    tab: usize,
    lines: Vec<Line>,
    picked: usize,
    diagram: Option<(String, usize, Vec<(String, String)>)>,
    help_title: String,
    help_text: String,
    options: Vec<(String, bool)>,
    /// The option the cursor is on while a value is chosen from the list.
    pub(super) choosing: Option<usize>,
    notes: Vec<String>,
    foot_note: Option<String>,
    pad: bool,
    ask_reset: bool,
    see: u8,
    /// The text's own scale (letters and button prompts, not the layout).
    text: f32,
    words: Words,
}

/// The look's own words in the language shown.
#[derive(Clone)]
struct Words {
    options: String,
    buttons: [(String, char); 5],
    reset_title: String,
    reset_text: String,
    yes: String,
    no: String,
}

/// The sizes of the new look's text: kept value, message key, scale (as Darner's).
const TEXTS: [(&str, &str, f32); 4] =
    [("small", "look.text.small", 1.0), ("medium", "look.text.medium", 1.12), ("large", "look.text.large", 1.25), ("xlarge", "look.text.xlarge", 1.4)];

fn text_size(s: &State) -> (&'static str, &'static str, f32) {
    let kept = menu::value(s, "text");
    TEXTS.iter().copied().find(|t| Some(t.0) == kept.as_deref()).unwrap_or(TEXTS[0])
}

/// The text size kept in the menu's file, by its name (`small` when none).
pub(super) fn text_name(s: &State) -> &'static str {
    text_size(s).0
}

/// The names of the text sizes, the default first.
pub(super) fn text_names() -> Vec<&'static str> {
    TEXTS.iter().map(|t| t.0).collect()
}

fn view(s:&State)->View {
    let tabs=tabs(s);let tab=s.menu.look.tab.min(tabs.len()-1);let list=rows(&tabs[tab]);
    let at=s.menu.look.row.get(tab).copied().unwrap_or(0).min(list.len()-1);
    let map=read(s);let mut lines=Vec::new();let mut picked=0;let mut n=0;let mut pending_any=false;
    for section in &tabs[tab].sections {
        lines.push(Line::Heading(section.title.to_uppercase()));
        for &item in &section.items {
            let Item::Batch(i)=item;if n==at {picked=lines.len();}n+=1;
            let f=field(i);let raw=batch_value(i,&map);let pending=raw!=running(s,i,&raw);pending_any|=pending;
            let choices=batch_choices(i,&map);let values=choices.iter().map(|v|batch_label(i,v,&map,false)).collect();
            lines.push(Line::Row{label:f.label.to_owned(),description:format!("{} | {}",f.description,if live(s,i){"Live"}else if here(s,i){"Restart"}else{extras::ELSEWHERE}),value:batch_label(i,&raw,&map,false),values,control:if f.switch {Control::Switch(if is_extra(i) {raw!=f.choices[0]}else{raw=="1"})}else if is_extra(i)&&EXTRA[i-EXTRA_FIRST].slider {Control::Slider}else{Control::Choice},dim:choices.len()==1,pending});
        }
    }
    let Item::Batch(i)=list[at];let f=field(i);let value=batch_value(i,&map);let choices=batch_choices(i,&map);
    let options=if is_control(i) {vec![("Rebind".into(),false),("Restore default".into(),false)]}else{choices.iter().map(|v|(batch_label(i,v,&map,true),v==&value)).collect()};
    let mut notes=vec![if !here(s,i) {extras::NOT_HERE.to_owned()} else {format!("{}\tCurrent session: {}",if live(s,i){"LIVE WHEN SUPPORTED"}else{"RESTART REQUIRED"},if i==21 && larp_gpu::dlssfg::running().is_none(){"None active".to_owned()}else{batch_name(i,&running(s,i,&value))})}];
    if is_control(i) {notes.push("Select or press Enter to bind a key. Release the initiating input, then press a key or Mouse3/4/5. Esc cancels; Delete clears. Reset restores the default. Some controls share keys in different gameplay contexts.".into());}
    if i==REFLEX_FIELD {
        let state=larp_gpu::reflex::session_note();
        notes[0]=format!("LIVE WHEN SUPPORTED\tRequested mode: {}",batch_name(i,&batch_running(i)));
        if !state.is_empty(){notes.push(state);}
    }
    if i==6 {notes.push("Sizes use the selected output resolution and 16-pixel alignment.".to_owned());}
    if f.optional {notes.push("Off removes the batch override; runtime default applies.".to_owned());}
    if i==21||i==22 {
        let status=larp_gpu::dlssfg::status();
        if !status.is_empty(){notes.push(status);}
        notes.push("FSR/DittoSR: up to 2x; MVFG: up to 6x; DLSS depends on GPU and unlocker support.".to_owned());
        if larp_gpu::dlssfg::generated_each()==0 {notes.push("No generated frames active right now.".to_owned());}
    }
    if i==20 {notes.push(format!("Unlocker installed: {}. Startup request: {}. Restart to change; actual DLSS FG availability depends on the runtime and GPU.",if std::env::var("VOID_MFG_INSTALLED").as_deref()==Ok("1"){"Yes"}else{"No"},batch_name(i,&batch_running(i))));}
    if i==7 {notes.push("Model hints depend on the installed DLSS model. Preset L remains the baseline.".to_owned());}
    if i==22 && map.get("LARP_FRAME_GENERATOR").is_some_and(|v|v=="off"){notes.push("Choose a frame generator first.".to_owned());}else if choices.len()==1 {notes.push("Fixed launch-script value.".to_owned());}
    let diagram=if tab==CONTROLS_TAB {Some((void_controls::profile().as_str().to_owned(),control_context(),BATCH[CONTROL_FIRST..].iter().filter(|f|control_in_context(f.key,control_context())).map(|f|(f.label.split(" (").next().unwrap_or(f.label).to_owned(),void_controls::format_binding(f.key))).collect()))}else{None};
    View {quick:menu::value(s,"quick_f10").as_deref()==Some("1"),diagram,chinese:false,title:concat!("VOID ", env!("VOID_RELEASE_VERSION"), " / SETTINGS").into(),tabs:tabs.iter().map(|t|t.name.to_uppercase()).collect(),tab,lines,picked,
        help_title:f.label.to_owned(),help_text:f.description.to_owned(),options,choosing:s.menu.look.choosing,notes,
        foot_note:s.menu.note.clone().or_else(||Some(if pending_any {"Click controls | Scroll rows | Right-click back | Some changes need restart"} else {"Click controls | Scroll rows | Right-click back"}.to_owned())),pad:s.menu.look.pad,ask_reset:s.menu.look.ask_reset,see:20,text:1.0,
        words:Words{options:"Options".into(),buttons:[("RESET TAB",'Y'),("RESET",'X'),("TAB",'T'),("SELECT",'A'),("BACK",'B')].map(|(w,k)|(w.to_owned(),k)),reset_title:"RESET THIS TAB?".into(),reset_text:if tab==CONTROLS_TAB {"Reset Custom to Classic PC? This replaces all custom bindings.".into()}else{"Restore the VOID defaults for this tab. Supported upscaling and FG changes apply live; others need restart.".into()},yes:"YES".into(),no:"NO".into()}}
}


/// Shows the menu as it stands in the new look, from the next present on.
/// False if it cannot be (the caller shows the classic panel).
pub(super) fn show(s: &State) -> bool {
    if s.opts.is_empty() {
        return false;
    }
    let v = view(s);
    // A first painting here, small, tells whether GDI paints at all.
    if paint(&v, 320, 180).is_none() {
        return false;
    }
    let generation=clear_mouse_hits();
    larp_gpu::overlay::show_painted(Arc::new(move |w, h| paint_interactive(&v, w, h, Some(generation))));
    true
}

// Mouse hit testing is generated by the painter, not a second approximation of its geometry.
#[derive(Clone, Copy)]
enum MouseHit { PadView(bool), PadBind(usize), Layout, Tab(usize), Row(usize, usize, u32), Slide(usize, usize, usize), Option(usize), Profile(usize), Context(usize), KeyboardDriving, CameraRecenter, CameraDelay(u8), MouseSensitivity(usize, u8), AimSensitivity(u8), Action(u32), Wheel(u32) }
#[derive(Clone, Copy)]
struct HitRect { x0:f32, y0:f32, x1:f32, y1:f32, hit:MouseHit }
struct MouseHits { generation:u64, rects:Vec<HitRect>, pending:Option<MouseHit> }
static MOUSE_HITS: std::sync::Mutex<MouseHits> = std::sync::Mutex::new(MouseHits { generation:0, rects:Vec::new(), pending:None });
fn mouse_hits() -> std::sync::MutexGuard<'static,MouseHits> { MOUSE_HITS.lock().unwrap_or_else(|e|e.into_inner()) }
pub(super) fn clear_mouse_hits() -> u64 {
    let mut m=mouse_hits();m.generation=m.generation.wrapping_add(1);m.rects.clear();m.pending=None;m.generation
}
pub(super) fn close_mouse(s:&mut State) {clear_mouse_hits();s.menu.look.ask_reset=false;}
fn add_hit(hits:&mut Vec<HitRect>, w:u32,h:u32,x0:f32,y0:f32,x1:f32,y1:f32,hit:MouseHit) {
    if x1>x0 && y1>y0 {hits.push(HitRect{x0:x0/w as f32,y0:y0/h as f32,x1:x1/w as f32,y1:y1/h as f32,hit});}
}
// Window-procedure thread only enqueues actions; settings state is owned by the input poll.
pub(crate) fn void_mouse_click(x:f32,y:f32) {
    let mut m=mouse_hits();
    let found=m.rects.iter().rev().find(|r|x>=r.x0&&x<r.x1&&y>=r.y0&&y<r.y1).map(|r|r.hit);
    if found.is_some(){m.pending=found;}
}
pub(crate) fn void_mouse_wheel(delta:i16) {
    if delta!=0 {let mut m=mouse_hits();if !m.rects.is_empty(){m.pending=Some(MouseHit::Wheel(if delta>0{UP}else{DOWN}));}}
}
pub(crate) fn void_mouse_back() {let mut m=mouse_hits();if !m.rects.is_empty(){m.pending=Some(MouseHit::Action(BACK));}}
pub(super) fn take_mouse_action(s:&mut State)->bool {
    let hit={mouse_hits().pending.take()};let Some(hit)=hit else{return false};
    let tabs=tabs(s);let n=tabs.len();if n==0{return false}
    s.menu.look.row.resize(n,0);let tab=s.menu.look.tab.min(n-1);s.menu.look.tab=tab;
    let list=rows(&tabs[tab]);if list.is_empty(){return false}
    let at=s.menu.look.row[tab].min(list.len()-1);
    if s.menu.look.ask_reset {if let MouseHit::Action(a)=hit {if a==CONFIRM||a==BACK{act_on(s,a);return true;}}return false;}
    match hit {
        MouseHit::PadView(on)=>{VOID_PAD_VIEW.store(on,std::sync::atomic::Ordering::Relaxed);},
        MouseHit::PadBind(k) if tab==CONTROLS_TAB && k<16=>{crate::modules::gameinput::void_pad_capture(k);},
        MouseHit::Layout=>{let next=if menu::value(s,"quick_f10").as_deref()==Some("1"){"0"}else{"1"};menu::set_value(s,"quick_f10",Some(next));},
        MouseHit::Tab(t) if t<n=>{s.menu.look.choosing=None;s.menu.look.tab=t;},
        MouseHit::Row(t,r,a) if t==tab&&r<list.len()=>{
            s.menu.look.choosing=None;s.menu.look.row[tab]=r;if a!=0{act_on(s,a);}
        },
        MouseHit::Profile(k) if tab==CONTROLS_TAB && k<3=>{let p=[void_controls::Profile::Classic,void_controls::Profile::Modern,void_controls::Profile::Custom][k];s.menu.note=Some(match void_controls::set_profile(p){Ok(_)=>format!("{} profile applied live.",p.label()),Err(e)=>format!("Could not save profile: {e}")});},
        MouseHit::KeyboardDriving if tab==CONTROLS_TAB && control_context()==1=>{let enabled=!void_controls::keyboard_driving_wanted();s.menu.note=Some(match void_controls::set_keyboard_driving(enabled){Ok(_)=>format!("Keyboard Driving {}. Restart game to apply.",if enabled{"on"}else{"off"}),Err(e)=>format!("Could not save: {e}")});},
        MouseHit::CameraRecenter if tab==CONTROLS_TAB && control_context()==1=>{let enabled=!void_controls::vehicle_auto_center();let mode=if enabled{void_controls::AutoCenterMode::Auto}else{void_controls::AutoCenterMode::Off};s.menu.note=Some(match void_controls::set_vehicle_auto_center_mode(mode){Ok(_)=>if crate::vehicle::auto_center_hook_active(){"Camera recenter saved and applied.".into()}else{"Saved; camera hook unavailable in this session.".into()},Err(e)=>format!("Could not save: {e}")});},
        MouseHit::CameraDelay(step) if tab==CONTROLS_TAB && control_context()==1 && step<=20=>{if void_controls::vehicle_auto_center(){let delay=f32::from(step)/2.0;s.menu.note=Some(match void_controls::void_set_camera_delay(delay){Ok(_)=>format!("Camera recenter delay: {delay:.1} s."),Err(e)=>format!("Could not save: {e}")});}},
        MouseHit::MouseSensitivity(context, step) if tab==CONTROLS_TAB && context==control_context() && step<=32=>{
            let value=mouse_slider_value(step);s.menu.note=Some(match void_controls::set_context_sensitivity(context,value){
                Ok(_)=>format!("{} mouse sensitivity: {value:.2}x",["On foot","Driving","Aircraft","Puzzles"][context]),
                Err(e)=>format!("Could not save sensitivity: {e}"),
            });
        },
        MouseHit::AimSensitivity(step) if tab==CONTROLS_TAB && control_context()==0 && step<=38=>{
            let value=(10.0+5.0*f32::from(step))/100.0;s.menu.note=Some(match void_controls::set_aim_sensitivity(value){
                Ok(_)=>format!("Aim sensitivity: {:.0}% of the on-foot mouse speed.",value*100.0),
                Err(e)=>format!("Could not save sensitivity: {e}"),
            });
        },
        MouseHit::Slide(t,r,to) if t==tab&&r<list.len()=>{
            s.menu.look.choosing=None;s.menu.look.row[tab]=r;let Item::Batch(i)=list[r];batch_set(s,i,to);
        },
        MouseHit::Context(k) if tab==CONTROLS_TAB && k<4=>{VOID_CONTROL_CONTEXT.store(k,std::sync::atomic::Ordering::Relaxed);s.menu.look.row[tab]=0;s.menu.look.choosing=None;},
        MouseHit::Option(k)=>{
            let Item::Batch(i)=list[at];
            let map=read(s);if k>=batch_choices(i,&map).len(){return false}
            s.menu.look.choosing=None;batch_set(s,i,k);
        },
        MouseHit::Action(a)|MouseHit::Wheel(a)=>act_on(s,a),
        _=>return false,
    }
    true
}

// ---------------------------------------------------------------- painting

type Rgb = (u8, u8, u8);

const PLUM_TL: Rgb = (0x08, 0x08, 0x08);
const PLUM_BL: Rgb = (0x00, 0x00, 0x00);
const PLUM_TR: Rgb = (0x08, 0x08, 0x08);
const PLUM_BR: Rgb = (0x00, 0x00, 0x00);
const WHITE: Rgb = (0xF5, 0xF5, 0xF5);
const IVORY: Rgb = (0x65, 0xFF, 0x35);
const INK: Rgb = (0x00, 0x00, 0x00);
const PINK: Rgb = (0xEE, 0xEE, 0xEE);
const DIM: Rgb = (0x85, 0x85, 0x85);

const TITLE_FACE: &str = "Segoe UI Semibold";
const HEAD_FACE: &str = "Segoe UI Semibold";
const BODY_FACE: &str = "Segoe UI";
const CHINESE_FACE: &str = "Microsoft YaHei UI";

#[repr(C)]
struct BitmapInfoHeader {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bit_count: u16,
    compression: u32,
    size_image: u32,
    x_pels_per_meter: i32,
    y_pels_per_meter: i32,
    clr_used: u32,
    clr_important: u32,
}

#[repr(C)]
struct BitmapInfo {
    header: BitmapInfoHeader,
    colors: [u32; 1],
}

#[repr(C)]
struct GdiSize {
    cx: i32,
    cy: i32,
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(hdc: *mut c_void) -> *mut c_void;
    fn DeleteDC(hdc: *mut c_void) -> i32;
    fn CreateDIBSection(
        hdc: *mut c_void,
        info: *const BitmapInfo,
        usage: u32,
        bits: *mut *mut c_void,
        section: *mut c_void,
        offset: u32,
    ) -> *mut c_void;
    fn SelectObject(hdc: *mut c_void, object: *mut c_void) -> *mut c_void;
    fn DeleteObject(object: *mut c_void) -> i32;
    #[allow(clippy::too_many_arguments)]
    fn CreateFontW(
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strikeout: u32,
        charset: u32,
        out_precision: u32,
        clip_precision: u32,
        quality: u32,
        pitch_and_family: u32,
        face: *const u16,
    ) -> *mut c_void;
    fn SetBkMode(hdc: *mut c_void, mode: i32) -> i32;
    fn SetTextColor(hdc: *mut c_void, color: u32) -> u32;
    fn TextOutW(hdc: *mut c_void, x: i32, y: i32, text: *const u16, count: i32) -> i32;
    fn GetTextExtentPoint32W(hdc: *mut c_void, text: *const u16, count: i32, size: *mut GdiSize) -> i32;
    fn GdiFlush() -> i32;
}

const TRANSPARENT: i32 = 1;
const ANTIALIASED_QUALITY: u32 = 4;
const DEFAULT_CHARSET: u32 = 1;

type Font = (&'static str, u32, i32);

/// A DIB section to paint on: shapes into its pixels, text with GDI as it
/// comes (GDI leaves the alpha byte of the pixels it touched at 0, which
/// [`Canvas::finish`] makes solid).
struct Canvas {
    dc: *mut c_void,
    bitmap: *mut c_void,
    old: *mut c_void,
    bits: *mut u8,
    w: i32,
    h: i32,
    fonts: HashMap<Font, *mut c_void>,
    chinese: bool,
}

impl Canvas {
    fn new(w: u32, h: u32, chinese: bool) -> Option<Canvas> {
        let info = BitmapInfo {
            header: BitmapInfoHeader {
                size: size_of::<BitmapInfoHeader>() as u32,
                width: w as i32,
                height: -(h as i32),
                planes: 1,
                bit_count: 32,
                compression: 0,
                size_image: 0,
                x_pels_per_meter: 0,
                y_pels_per_meter: 0,
                clr_used: 0,
                clr_important: 0,
            },
            colors: [0],
        };
        // SAFETY: a DC and a DIB section of our own, released in `drop`.
        unsafe {
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            if dc.is_null() {
                return None;
            }
            let mut bits: *mut c_void = std::ptr::null_mut();
            let bitmap = CreateDIBSection(dc, &info, 0, &mut bits, std::ptr::null_mut(), 0);
            if bitmap.is_null() || bits.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bitmap);
            SetBkMode(dc, TRANSPARENT);
            Some(Canvas { dc, bitmap, old, bits: bits.cast(), w: w as i32, h: h as i32, fonts: HashMap::new(), chinese })
        }
    }

    fn px(&mut self) -> &mut [u8] {
        // SAFETY: the DIB section's pixels, 4 bytes each, ours while the canvas lives; GDI's
        // drawing so far is finished first.
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, (self.w * self.h * 4) as usize)
        }
    }

    fn font(&mut self, (face, px, weight): Font) -> *mut c_void {
        let face = if self.chinese { CHINESE_FACE } else { face };
        *self.fonts.entry((face, px, weight)).or_insert_with(|| {
            let name: Vec<u16> = face.encode_utf16().chain([0]).collect();
            // SAFETY: a font of our own, deleted in `drop`.
            unsafe { CreateFontW(-(px as i32), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, 0, 0, ANTIALIASED_QUALITY, 0, name.as_ptr()) }
        })
    }

    fn width(&mut self, text: &str, font: Font) -> f32 {
        let f = self.font(font);
        let wide: Vec<u16> = text.encode_utf16().collect();
        let mut size = GdiSize { cx: 0, cy: 0 };
        // SAFETY: our DC and font; the text and size are ours.
        unsafe {
            SelectObject(self.dc, f);
            GetTextExtentPoint32W(self.dc, wide.as_ptr(), wide.len() as i32, &mut size);
        }
        size.cx as f32
    }

    /// Text at `x` with its middle at `mid`.
    fn text(&mut self, x: f32, mid: f32, text: &str, font: Font, (r, g, b): Rgb) {
        let f = self.font(font);
        let wide: Vec<u16> = text.encode_utf16().collect();
        let top = mid - font.1 as f32 * if font.0 == BODY_FACE { 0.70 } else { 0.62 };
        // SAFETY: our DC and font; the text is ours.
        unsafe {
            SelectObject(self.dc, f);
            SetTextColor(self.dc, u32::from(r) | u32::from(g) << 8 | u32::from(b) << 16);
            TextOutW(self.dc, x.round() as i32, top.round() as i32, wide.as_ptr(), wide.len() as i32);
        }
    }

    fn text_right(&mut self, right: f32, mid: f32, text: &str, font: Font, rgb: Rgb) {
        let w = self.width(text, font);
        self.text(right - w, mid, text, font, rgb);
    }

    /// `text` cut with "…" to fit `room`.
    fn fitted(&mut self, text: &str, font: Font, room: f32) -> String {
        if self.width(text, font) <= room {
            return text.to_owned();
        }
        let chars: Vec<char> = text.chars().collect();
        for n in (0..chars.len()).rev() {
            let cut = chars[..n].iter().collect::<String>().trim_end().to_owned() + "…";
            if self.width(&cut, font) <= room {
                return cut;
            }
        }
        String::new()
    }

    /// `text` broken into lines no wider than `room`.
    fn wrap(&mut self, text: &str, font: Font, room: f32) -> Vec<String> {
        let mut lines = Vec::new();
        let mut line = String::new();
        let cjk = text.chars().any(|c| larp_core::i18n::char_width(c) > 1);
        let pieces: Vec<String> =
            if cjk { text.chars().map(String::from).collect() } else { text.split_whitespace().map(|w| format!("{w} ")).collect() };
        for p in pieces {
            let next = format!("{line}{p}");
            if !line.is_empty() && self.width(next.trim_end(), font) > room {
                lines.push(line.trim_end().to_owned());
                line = p;
            } else {
                line = next;
            }
        }
        if !line.trim().is_empty() {
            lines.push(line.trim_end().to_owned());
        }
        lines
    }

    /// `rgb` over pixel `(x, y)` by `a`; `solid`: the pixel becomes as solid as that much of it.
    fn put(px: &mut [u8], w: i32, h: i32, x: i32, y: i32, (r, g, b): Rgb, a: f32, solid: bool) {
        if x < 0 || y < 0 || x >= w || y >= h || a <= 0.0 {
            return;
        }
        let a = a.min(1.0);
        let i = (y * w + x) as usize * 4;
        let p = &mut px[i..i + 4];
        p[0] = mix(p[0], b, a);
        p[1] = mix(p[1], g, a);
        p[2] = mix(p[2], r, a);
        if solid {
            let old = if p[3] == 0 { 255.0 } else { f32::from(p[3]) };
            p[3] = (old + (255.0 - old) * a).round().clamp(1.0, 255.0) as u8;
        }
    }

    // The exact user-supplied controller artwork, decoded to RGBA at packaging time.
    fn controller_image(&mut self, x0:f32,y0:f32,x1:f32,y1:f32) {
        const IMG:&[u8;1920*1104*4]=include_bytes!("controller.rgba");
        let (w,h)=(self.w,self.h);let px=self.px();
        for y in (y0.floor() as i32).max(0)..(y1.ceil() as i32).min(h) {
            let sy=(((y as f32+0.5-y0)/(y1-y0))*1104.).clamp(0.,1103.) as usize;
            for x in (x0.floor() as i32).max(0)..(x1.ceil() as i32).min(w) {
                let sx=(((x as f32+0.5-x0)/(x1-x0))*1920.).clamp(0.,1919.) as usize;
                let i=(sy*1920+sx)*4;let a=IMG[i+3] as f32/255.;
                if a>0. {Self::put(px,w,h,x,y,(IMG[i],IMG[i+1],IMG[i+2]),a,true);}
            }
        }
    }

    fn rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, rgb: Rgb, a: f32, solid: bool) {
        let (w, h) = (self.w, self.h);
        let px = self.px();
        for y in (y0.floor() as i32).max(0)..(y1.ceil() as i32).min(h) {
            let cy = (y1.min(y as f32 + 1.0) - y0.max(y as f32)).clamp(0.0, 1.0);
            for x in (x0.floor() as i32).max(0)..(x1.ceil() as i32).min(w) {
                let cx = (x1.min(x as f32 + 1.0) - x0.max(x as f32)).clamp(0.0, 1.0);
                Self::put(px, w, h, x, y, rgb, a * cx * cy, solid);
            }
        }
    }

    fn gradient(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, left: Rgb, right: Rgb) {
        let (w, h) = (self.w, self.h);
        let px = self.px();
        let span = (x1 - x0).max(1.0);
        for x in (x0.floor() as i32).max(0)..(x1.ceil() as i32).min(w) {
            let t = ((x as f32 + 0.5 - x0) / span).clamp(0.0, 1.0);
            let cx = (x1.min(x as f32 + 1.0) - x0.max(x as f32)).clamp(0.0, 1.0);
            let c = mix_rgb(left, right, t);
            for y in (y0.floor() as i32).max(0)..(y1.ceil() as i32).min(h) {
                let cy = (y1.min(y as f32 + 1.0) - y0.max(y as f32)).clamp(0.0, 1.0);
                Self::put(px, w, h, x, y, c, cx * cy, true);
            }
        }
    }

    fn outline(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, t: f32, rgb: Rgb, a: f32) {
        self.rect(x0, y0, x1, y0 + t, rgb, a, true);
        self.rect(x0, y1 - t, x1, y1, rgb, a, true);
        self.rect(x0, y0 + t, x0 + t, y1 - t, rgb, a, true);
        self.rect(x1 - t, y0 + t, x1, y1 - t, rgb, a, true);
    }

    /// A shape by its signed distance (negative inside) over its box, smoothed at the edge.
    fn shape(&mut self, (x0, y0, x1, y1): (f32, f32, f32, f32), rgb: Rgb, a: f32, solid: bool, d: impl Fn(f32, f32) -> f32) {
        let (w, h) = (self.w, self.h);
        let px = self.px();
        for y in (y0.floor() as i32 - 1).max(0)..(y1.ceil() as i32 + 1).min(h) {
            for x in (x0.floor() as i32 - 1).max(0)..(x1.ceil() as i32 + 1).min(w) {
                let cover = (0.5 - d(x as f32 + 0.5, y as f32 + 0.5)).clamp(0.0, 1.0);
                if cover > 0.0 {
                    Self::put(px, w, h, x, y, rgb, a * cover, solid);
                }
            }
        }
    }

    fn capsule(&mut self, x: f32, y: f32, w: f32, h: f32, rgb: Rgb) {
        let r = h / 2.0;
        let (ax, bx, cy) = (x + r, x + w - r, y + r);
        self.shape((x, y, x + w, y + h), rgb, 1.0, true, |px, py| {
            let qx = px.clamp(ax, bx);
            ((px - qx).powi(2) + (py - cy).powi(2)).sqrt() - r
        });
    }

    fn disc(&mut self, cx: f32, cy: f32, r: f32, rgb: Rgb) {
        self.shape((cx - r, cy - r, cx + r, cy + r), rgb, 1.0, true, |px, py| ((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - r);
    }

    fn ring(&mut self, cx: f32, cy: f32, r: f32, t: f32, rgb: Rgb) {
        self.shape((cx - r - t, cy - r - t, cx + r + t, cy + r + t), rgb, 1.0, true, |px, py| {
            (((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - r).abs() - t / 2.0
        });
    }

    fn line(&mut self, (ax, ay): (f32, f32), (bx, by): (f32, f32), t: f32, rgb: Rgb) {
        let (dx, dy) = (bx - ax, by - ay);
        let len2 = (dx * dx + dy * dy).max(1e-6);
        let r = t / 2.0;
        let b = (ax.min(bx) - r, ay.min(by) - r, ax.max(bx) + r, ay.max(by) + r);
        self.shape(b, rgb, 1.0, true, |px, py| {
            let s = (((px - ax) * dx + (py - ay) * dy) / len2).clamp(0.0, 1.0);
            ((px - ax - s * dx).powi(2) + (py - ay - s * dy).powi(2)).sqrt() - r
        });
    }

    /// A chevron pointing left or right, its middle at `(x, y)`, `h` high.
    fn chevron(&mut self, x: f32, y: f32, h: f32, right: bool, rgb: Rgb) {
        let w = h * 0.45 * if right { 1.0 } else { -1.0 };
        let t = (h * 0.13).max(1.4);
        self.line((x - w / 2.0, y - h / 2.0), (x + w / 2.0, y), t, rgb);
        self.line((x + w / 2.0, y), (x - w / 2.0, y + h / 2.0), t, rgb);
    }

    /// The picture as RGBA: GDI's letters (alpha left at 0) made solid.
    fn finish(mut self) -> Vec<[u8; 4]> {
        self.px().chunks_exact(4).map(|p| [p[2], p[1], p[0], if p[3] == 0 { 255 } else { p[3] }]).collect()
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: objects created by `new` and `font`, deselected before deletion.
        unsafe {
            SelectObject(self.dc, self.old);
            for &f in self.fonts.values() {
                DeleteObject(f);
            }
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

fn mix(a: u8, b: u8, t: f32) -> u8 {
    (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round().clamp(0.0, 255.0) as u8
}

fn mix_rgb(a: Rgb, b: Rgb, t: f32) -> Rgb {
    (mix(a.0, b.0, t), mix(a.1, b.1, t), mix(a.2, b.2, t))
}

/// The reference's measures scaled into the picture: `k` reference pixels to one, and the
/// 16:9 area's corner.
#[derive(Clone, Copy)]
struct Geo {
    k: f32,
    ox: f32,
    oy: f32,
    /// The text's own scale ([`TEXTS`]).
    text: f32,
}

impl Geo {
    fn x(&self, v: f32) -> f32 {
        self.ox + v * self.k
    }
    fn y(&self, v: f32) -> f32 {
        self.oy + v * self.k
    }
    fn s(&self, v: f32) -> f32 {
        v * self.k
    }
    fn px(&self, v: f32) -> u32 {
        (v * self.k * self.text).round().max(8.0) as u32
    }
}

/// A row's control at the right of the list, its middle at `mid`.
#[allow(clippy::too_many_arguments)]
/// Where a slider begins and ends across the list.
const SLIDER: (f32, f32) = (590.0, 800.0);

fn draw_control(
    c: &mut Canvas,
    geo: Geo,
    control: Control,
    value: &str,
    values: &[String],
    mid: f32,
    arrow_right: f32,
    picked: bool,
    dim: bool,
    font: Font,
    label_end: f32,
    yes_no: (&str, &str),
) {
    let ink = if dim { DIM } else { WHITE };
    let chevron_h = geo.s(17.0);
    match control {
        Control::Switch(on) => {
            // The word, then the switch at the right.
            let (x, wd, ht) = (geo.x(875.0), geo.s(61.0), geo.s(28.0));
            let track = if dim { (0x29, 0x29, 0x29) } else if on { PINK } else if picked { (0x48, 0x48, 0x48) } else { (0x29, 0x29, 0x29) };
            c.capsule(x, mid - ht / 2.0, wd, ht, track);
            let r = ht / 2.0 - geo.s(3.0);
            let cx = if on { x + wd - ht / 2.0 } else { x + ht / 2.0 };
            c.disc(cx, mid, r, if on && !dim { INK } else { WHITE });
            c.text_right(geo.x(855.0), mid, if on { yes_no.0 } else { yes_no.1 }, font, ink);
        }
        Control::Slider => {
            let at = values.iter().position(|v| v == value).unwrap_or(0) as f32 / (values.len().max(2) - 1) as f32;
            let (left, right) = (geo.x(SLIDER.0), geo.x(SLIDER.1));
            let knob = left + (right - left) * at;
            let half = geo.s(2.5).max(1.0);
            c.rect(left, mid - half, right, mid + half, (0x48, 0x48, 0x48), 1.0, true);
            c.rect(left, mid - half, knob, mid + half, if dim { DIM } else { PINK }, 1.0, true);
            c.disc(knob, mid, geo.s(if picked { 11.0 } else { 9.0 }), if dim { DIM } else { PINK });
            let shown = c.fitted(value, font, geo.s(130.0));
            c.text_right(geo.x(948.0), mid, &shown, font, ink);
        }
        Control::Choice => {
            // As Darner's: the value, its place in the list ("1 / 4"), then both arrows at the right.
            let field_left = geo.x(570.0).max(label_end + geo.s(12.0)).min(geo.x(850.0));
            c.rect(field_left, mid - geo.s(22.0), geo.x(948.0), mid + geo.s(22.0), (0x08, 0x08, 0x08), 1.0, true);
            c.outline(field_left, mid - geo.s(22.0), geo.x(948.0), mid + geo.s(22.0), geo.s(1.0).max(1.0), if picked { PINK } else { (0x48, 0x48, 0x48) }, 1.0);
            let left = geo.x(arrow_right - 36.0);
            let right = geo.x(arrow_right);
            let at = values.iter().position(|v| v == value);
            let mut end = geo.x(855.0);
            if let (Some(i), true) = (at, values.len() > 1) {
                let count = format!("{}  /  {}", i + 1, values.len());
                c.text_right(end, mid, &count, font, ink);
                end -= c.width(&count, font) + geo.s(26.0);
            }
            let room = (end - field_left - geo.s(10.0)).max(0.0);
            match value.split_once(" (") {
                // Too long for one line: what is in the brackets goes under the name.
                Some((name, more)) if c.width(value, font) > room => {
                    let (upper, lower) = ((font.0, geo.px(20.0), font.2), (font.0, geo.px(16.0), font.2));
                    let more = c.fitted(more.trim_end_matches(')'), lower, room);
                    c.text_right(end, mid - geo.s(10.0), name, upper, ink);
                    c.text_right(end, mid + geo.s(11.0), &more, lower, ink);
                }
                _ => {
                    let shown = c.fitted(value, font, room);
                    c.text_right(end, mid, &shown, font, ink);
                }
            }
            if values.len() > 1 {
                c.chevron(left, mid, chevron_h, false, ink);
                c.chevron(right, mid, chevron_h, true, ink);
            }
        }
    }
}

/// A button's word and its key at the foot, ending at `right`. Where it begins.
#[allow(clippy::too_many_arguments)]
fn foot_button(c: &mut Canvas, geo: Geo, right: f32, mid: f32, word: &str, key: char, pad: bool, px: u32) -> f32 {
    let r = geo.s(17.0) * geo.text;
    let gap = geo.s(14.0) * geo.text;
    let key_font = (HEAD_FACE, geo.px(19.0), 400);
    let boxed = |c: &mut Canvas, k: &str| {
        let kw = c.width(k, key_font);
        let key_w = kw + geo.s(22.0);
        c.outline(right - key_w, mid - r, right, mid + r, geo.s(2.0).max(1.0), WHITE, 1.0);
        c.text(right - key_w + geo.s(11.0), mid, k, key_font, WHITE);
        key_w
    };
    let key_w = if key == 'T' {
        boxed(c, if pad { "LB / RB" } else { "Q / E" })
    } else if pad {
        let cx = right - r;
        c.ring(cx, mid, r - geo.s(1.0), geo.s(2.2), WHITE);
        let k = key.to_string();
        let kf = (HEAD_FACE, geo.px(22.0), 400);
        let kw = c.width(&k, kf);
        c.text(cx - kw / 2.0, mid, &k, kf, WHITE);
        2.0 * r
    } else {
        boxed(
            c,
            match key {
                'A' => "ENTER",
                'X' => "SPACE",
                'Y' => "F",
                _ => "ESC",
            },
        )
    };
    let font = (HEAD_FACE, px, 400);
    let ww = c.width(word, font);
    let x = right - key_w - gap - ww;
    c.text(x, mid, word, font, WHITE);
    x
}

/// The picture of `v` for an output `w` x `h`.
fn paint(v: &View, w: u32, h: u32) -> Option<(u32, u32, Vec<[u8; 4]>)> {
    paint_interactive(v,w,h,None)
}
fn paint_interactive(v: &View, w:u32,h:u32,generation:Option<u64>) -> Option<(u32,u32,Vec<[u8;4]>)> {
    let mut hits:Vec<HitRect>=Vec::new();
    if w < 64 || h < 36 {
        return None;
    }
    if v.quick && !v.ask_reset { return paint_quick(v,w,h,generation); }
    let mut c = Canvas::new(w, h, v.chinese)?;
    let k = (w as f32 / 1920.0).min(h as f32 / 1080.0);
    let geo = Geo { k, ox: (w as f32 - 1920.0 * k) / 2.0, oy: (h as f32 - 1080.0 * k) / 2.0, text: v.text };
    // The background: the plum gradient (darkest bottom left, lightest top right), see-through.
    {
        let alpha = (255.0 * (1.0 - f32::from(v.see) / 100.0)).round() as u8;
        let (fw, fh) = ((w.max(2) - 1) as f32, (h.max(2) - 1) as f32);
        let px = c.px();
        for y in 0..h as usize {
            let t = y as f32 / fh;
            let (l, r) = (mix_rgb(PLUM_TL, PLUM_BL, t), mix_rgb(PLUM_TR, PLUM_BR, t));
            for x in 0..w as usize {
                let mut col = mix_rgb(l, r, x as f32 / fw);
                let dx=(x as f32/fw-0.79)*1.6;let dy=t-0.24;let radius=(dx*dx+dy*dy).sqrt();let ring=(1.0-((radius-0.16).abs()/0.04)).max(0.0);let disk=(1.0-((dx*dx+(dy+dx*0.22).powi(2)*10.0).sqrt()-0.24).abs()/0.065).max(0.0);let star=if ((x as u32).wrapping_mul(73856093)^(y as u32).wrapping_mul(19349663))%997==0{77}else{0};let glow=(ring*65.0+disk*80.0) as u8+star;col=if radius<0.13{(2,2,2)}else{(col.0.saturating_add(glow),col.1.saturating_add(glow),col.2.saturating_add(glow))};
                let i = (y * w as usize + x) * 4;
                px[i..i + 4].copy_from_slice(&[col.2, col.1, col.0, alpha]);
            }
        }
    }
    let line_t = geo.s(1.5).max(1.0);
    let tab_font = (TITLE_FACE, geo.px(27.0), 400);
    let heading_font = (HEAD_FACE, geo.px(35.0), 400);
    let label_font = (BODY_FACE, geo.px(24.0), 400);
    let help_font = (BODY_FACE, geo.px(25.0), 400);
    let help_strong = (BODY_FACE, geo.px(25.0), 600);

    // The title and the tabs.
    c.text(geo.x(33.0), geo.y(45.0), &v.title, (TITLE_FACE, geo.px(37.0), 400), WHITE);
    c.rect(geo.x(1490.0),geo.y(12.0),geo.x(1900.0),geo.y(72.0),(15,15,19),0.95,true);
    c.outline(geo.x(1490.0),geo.y(12.0),geo.x(1900.0),geo.y(72.0),line_t,PINK,0.9);
    let layout_label=if v.quick {"FULLSCREEN F10"}else{"QUICK F10"};
    c.text(geo.x(1510.0),geo.y(45.0),layout_label,(BODY_FACE,geo.px(26.0),600),WHITE);
    add_hit(&mut hits,w,h,geo.x(1490.0),geo.y(12.0),geo.x(1900.0),geo.y(80.0),MouseHit::Layout);
    // As Darner's tab bar: a narrow strip over the list's width, each tab a light see-through
    // block as wide as its name, slanted at both sides, the tab shown white with dark letters.
    // What does not fit is hidden, faded out where it begins; the strip slides so the tab shown
    // is in sight. The keys that turn the tabs at both ends.
    let (ty0, ty1) = (geo.y(77.0), geo.y(112.0));
    let tmid = (ty0 + ty1) / 2.0;
    let (key_l, key_r) = if v.pad { ("LB", "RB") } else { ("Q", "E") };
    let (room0, room1) = (geo.x(76.0), geo.x(1480.0));
    let (pad_x, gap, slant, fade) = (geo.s(15.0), geo.s(6.0), geo.s(0.0), geo.s(56.0));
    let widths: Vec<f32> = v.tabs.iter().map(|n| c.width(n, tab_font) + 2.0 * pad_x).collect();
    let mut starts = Vec::with_capacity(widths.len());
    let mut x = 0.0;
    for wd in &widths {
        starts.push(x);
        x += wd + gap;
    }
    let row_len = x - gap;
    let room = room1 - room0;
    let shown_end = starts[v.tab] + widths[v.tab] + if v.tab + 1 < widths.len() { fade } else { 0.0 };
    let shift = (shown_end - room).max(0.0).min((row_len - room).max(0.0));
    // The strip's ground before the tabs: what hidden parts and the fade go back to.
    let (sx0, sx1) = (0u32, ((room1 + slant * 2.0 + geo.s(400.0)) as u32).min(w));
    let (sy0, sy1) = ((ty0.floor() as u32).saturating_sub(1), (ty1.ceil() as u32 + 1).min(h));
    let ground: Vec<[u8; 4]> = {
        let bits = c.px();
        (sy0..sy1)
            .flat_map(|y| (sx0..sx1).map(move |x| (x, y)))
            .map(|(x, y)| {
                let i = ((y * w + x) * 4) as usize;
                [bits[i], bits[i + 1], bits[i + 2], bits[i + 3]]
            })
            .collect()
    };
    for (i, name) in v.tabs.iter().enumerate() {
        let x0 = room0 + starts[i] - shift;
        let x1 = x0 + widths[i];
        if x1 <= room0 - slant || x0 >= room1 + slant {
            continue;
        }
        add_hit(&mut hits,w,h,x0.max(room0),ty0,x1.min(room1),ty1,MouseHit::Tab(i));
        let active = i == v.tab;
        let (hh, s) = (ty1 - ty0, slant);
        // Both sides lean as "/": the bottom further left than the top.
        c.shape((x0 - s, ty0, x1 + s, ty1), if active { PINK } else { (0x1D, 0x1D, 0x1D) }, 1.0, true, |px, py| {
            let off = s * ((py - ty0) / hh - 0.5);
            (x0 - off - px).max(px - (x1 - off)).max(ty0 - py).max(py - ty1)
        });
        let tw = c.width(name, tab_font);
        c.text(x0 + (widths[i] - tw) / 2.0, tmid, name, tab_font, if active { INK } else { WHITE });
    }
    // Past the ends: the ground again; just inside an end with more hidden past it, a fade to it.
    let (hidden_l, hidden_r) = (shift > 0.5, row_len - shift > room + 0.5);
    {
        let out = c.px();
        for y in sy0..sy1 {
            for x in sx0..sx1 {
                let fx = x as f32 + 0.5;
                let back = if fx < room0 || fx > room1 {
                    1.0
                } else if hidden_r && fx > room1 - fade {
                    (fx - (room1 - fade)) / fade
                } else if hidden_l && fx < room0 + fade {
                    ((room0 + fade) - fx) / fade
                } else {
                    0.0
                };
                if back > 0.0 {
                    let g = ground[((y - sy0) * (sx1 - sx0) + (x - sx0)) as usize];
                    let (i, k) = (((y * w + x) * 4) as usize, back.min(1.0));
                    for b in 0..3 {
                        out[i + b] = (f32::from(out[i + b]) * (1.0 - k) + f32::from(g[b]) * k).round() as u8;
                    }
                    // GDI's letters leave the alpha at 0: the ground's is kept.
                    out[i + 3] = g[3].max(out[i + 3]);
                }
            }
        }
    }
    let right_key = (room0 + row_len.min(room) + geo.s(35.0)).min(room1 + geo.s(35.0));
    for (kname, kx) in [(key_l, geo.x(48.0)), (key_r, right_key)] {
        let kf = (HEAD_FACE, geo.px(19.0), 700);
        let kw = c.width(kname, kf);
        let (bw, bh) = ((kw + geo.s(12.0)).max(geo.s(30.0)), geo.s(22.0));
        c.rect(kx - bw / 2.0, tmid - bh / 2.0, kx + bw / 2.0, tmid + bh / 2.0, WHITE, 1.0, true);
        c.text(kx - kw / 2.0, tmid, kname, kf, INK);
    }

    // The list: rows always 68 high (the list scrolls), a heading 68 high with 30 before it.
    let (top, bottom): (f32, f32) = (171.0, 850.0);
    let mut ys: Vec<(f32, f32)> = Vec::with_capacity(v.lines.len());
    let mut y = top;
    for (i, l) in v.lines.iter().enumerate() {
        if matches!(l, Line::Heading(_)) && i > 0 {
            y += 30.0;
        }
        ys.push((y, y + 68.0));
        y += 68.0;
    }
    let content_end = y;
    let mut scroll: f32 = 0.0;
    if let Some(&(_, end)) = ys.get(v.picked) {
        let at = v.picked;
        let first = if at > 0 && matches!(v.lines[at - 1], Line::Heading(_)) { at - 1 } else { at };
        if end > bottom {
            scroll = end - bottom;
        }
        if ys[first].0 - scroll < top {
            scroll = ys[first].0 - top;
        }
    }
    scroll = scroll.clamp(0.0, (content_end - bottom).max(0.0));
    let (lx0, lx1): (f32, f32) = (33.0, 970.0);
    let arrow_right = 925.0;
    let yes_no = (t("menu.choice.on"), t("menu.choice.off"));
    let mut counter = (0, 0);
    for (i, (l, &(y0, y1))) in v.lines.iter().zip(&ys).enumerate() {
        if matches!(l, Line::Row { .. }) {
            counter.1 += 1;
            if i == v.picked {
                counter.0 = counter.1;
            }
        }
        let (y0, y1) = (y0 - scroll, y1 - scroll);
        if y0 < top - 0.5 || y1 > bottom + 0.5 {
            continue;
        }
        // A heading is not left at the foot without its first row.
        if matches!(l, Line::Heading(_)) && ys.get(i + 1).is_some_and(|&(_, next)| next - scroll > bottom + 0.5) {
            continue;
        }
        let mid = geo.y((y0 + y1) / 2.0);
        match l {
            Line::Heading(title) => c.text(geo.x(lx0), geo.y(y0 + 35.0), title, heading_font, WHITE),
            Line::Row { label, description, value, values, control, dim, pending } => {
                let row=counter.1-1;
                let a=geo.x(lx0);let b=geo.x(lx1);let ytop=geo.y(y0);let ybottom=geo.y(y1);
                let field=geo.x(570.0);
                add_hit(&mut hits,w,h,a,ytop,field,ybottom,MouseHit::Row(v.tab,row,0));
                if matches!(control,Control::Slider) {
                    add_hit(&mut hits,w,h,field,ytop,b,ybottom,MouseHit::Row(v.tab,row,CONFIRM));
                    // Each step is reached from halfway to the ones beside it.
                    let wide=(SLIDER.1-SLIDER.0)/(values.len().max(2)-1) as f32;
                    for step in 0..values.len() {
                        let x=SLIDER.0+wide*step as f32;
                        add_hit(&mut hits,w,h,geo.x(x-wide/2.0),ytop,geo.x(x+wide/2.0),ybottom,MouseHit::Slide(v.tab,row,step));
                    }
                } else if matches!(control,Control::Switch(_)) {
                    add_hit(&mut hits,w,h,field,ytop,b,ybottom,MouseHit::Row(v.tab,row,CONFIRM));
                } else {
                    add_hit(&mut hits,w,h,field,ytop,geo.x(870.0),ybottom,MouseHit::Row(v.tab,row,CONFIRM));
                    add_hit(&mut hits,w,h,geo.x(870.0),ytop,geo.x(907.0),ybottom,MouseHit::Row(v.tab,row,LEFT));
                    add_hit(&mut hits,w,h,geo.x(907.0),ytop,b,ybottom,MouseHit::Row(v.tab,row,RIGHT));
                }
                let picked = i == v.picked;
                let ink = if *dim { DIM } else { WHITE };
                let fill = if picked { (0x1D, 0x1D, 0x1D) } else { (0x11, 0x11, 0x11) };
                let edge = if picked { PINK } else { (0x29, 0x29, 0x29) };
                c.rect(geo.x(lx0), geo.y(y0 + 3.0), geo.x(lx1), geo.y(y1 - 3.0), fill, 1.0, true);
                c.outline(geo.x(lx0), geo.y(y0 + 3.0), geo.x(lx1), geo.y(y1 - 3.0), line_t, edge, 1.0);
                if picked {
                    c.rect(geo.x(lx0), geo.y(y0 + 3.0), geo.x(lx0 + 4.0), geo.y(y1 - 3.0), PINK, 1.0, true);
                }
                if *pending {
                    c.disc(geo.x(lx0 + 7.0), mid, geo.s(3.5), PINK);
                }
                let label = c.fitted(label, label_font, geo.s(490.0));
                c.text(geo.x(lx0 + 16.0), mid - geo.s(15.0), &label, label_font, ink);
                let small = (BODY_FACE, geo.px(17.0), 400);
                // What is too long loses its end, not whether it changes live.
                let (about, state) = description.rsplit_once(" | ").unwrap_or((description, ""));
                let state = if state.is_empty() { String::new() } else { format!(" | {state}") };
                let room = geo.s(510.0) - c.width(&state, small);
                let detail = c.fitted(about, small, room) + &state;
                c.text(geo.x(lx0 + 16.0), mid + geo.s(15.0), &detail, small, DIM);
                let label_end = geo.x(lx0 + 16.0) + c.width(&label, label_font);
                draw_control(&mut c, geo, *control, value, values, mid, arrow_right, picked, *dim, label_font, label_end, yes_no);
            }
        }
    }
    // Where the row picked is in the list, under it at the left: "17 / 24".
    if counter.0 > 0 {
        let (cf, cy) = ((BODY_FACE, geo.px(23.0), 400), geo.y(879.0));
        let here = counter.0.to_string();
        let rest = format!("  /  {}", counter.1);
        c.text(geo.x(lx0), cy, &here, cf, WHITE);
        let hw = c.width(&here, cf);
        c.text(geo.x(lx0) + hw, cy, &rest, cf, DIM);
    }
    // More above or below: a thin light bar at the list's right, as long as the part shown.
    let total = content_end - top;
    if total > bottom - top + 0.5 {
        let (bx0, bx1) = (geo.x(978.0), geo.x(985.0));
        let shown = (bottom - top) / total;
        let t0 = top + (bottom - top) * (scroll / total);
        let t1 = (t0 + (bottom - top) * shown).min(bottom);
        c.rect(bx0, geo.y(t0), bx1, geo.y(t1), WHITE, 0.3, true);
    }

    // The help on the right: the title level with the first heading, a pink line under it,
    // then the text 39 a line.
    if let Some((profile, context, bindings)) = &v.diagram {
        let x0=1182.0;let y0=top;
        let pad_on=VOID_PAD_VIEW.load(std::sync::atomic::Ordering::Relaxed);
        for (i,(label,on)) in [("KEYBOARD & MOUSE",false),("CONTROLLER",true)].iter().enumerate(){let x=x0+i as f32*335.;c.rect(geo.x(x),geo.y(y0-48.),geo.x(x+320.),geo.y(y0-8.),if *on==pad_on{PINK}else{WHITE},if *on==pad_on{0.85}else{0.12},true);c.text(geo.x(x+12.),geo.y(y0-28.),label,(BODY_FACE,geo.px(19.),600),if *on==pad_on{INK}else{WHITE});add_hit(&mut hits,w,h,geo.x(x),geo.y(y0-48.),geo.x(x+320.),geo.y(y0-8.),MouseHit::PadView(*on));}
        if pad_on {
        let map=crate::modules::gameinput::void_pad_map();let target=crate::modules::gameinput::void_pad_target();
        let names=["Menu","View","A","B","X","Y","Up","Down","Left","Right","LB","RB","L3","R3","LT","RT"];
        let actions=["Pause / Menu", "Camera / View", "Sprint / Handbrake", "Reload / Cancel", "Jump / Melee", "Enter / Exit vehicle", "Phone / Menu up", "Character switch", "Radio / Context", "Interact", "Weapon wheel", "Cover / Vehicle fire", "Crouch / Horn", "Look behind", "Aim / Brake", "Fire / Accelerate"];
        let f=(BODY_FACE,geo.px(21.),400);
        hits.retain(|r|r.y1<=geo.y(112.)/h as f32);
        c.rect(geo.x(25.),geo.y(118.),geo.x(1895.),geo.y(1000.),(8,8,13),1.,true);
        for (i,(label,on)) in [("KEYBOARD & MOUSE",false),("CONTROLLER",true)].iter().enumerate(){let x=40.+i as f32*335.;c.rect(geo.x(x),geo.y(125.),geo.x(x+320.),geo.y(165.),if *on{PINK}else{WHITE},if *on{0.85}else{0.12},true);c.text(geo.x(x+12.),geo.y(145.),label,(BODY_FACE,geo.px(19.),600),if *on{INK}else{WHITE});add_hit(&mut hits,w,h,geo.x(x),geo.y(125.),geo.x(x+320.),geo.y(165.),MouseHit::PadView(*on));}
        c.text(geo.x(750.),geo.y(145.),if target<16{"Release, then press the new physical button. Esc cancels."}else{"Click an action label to rebind it."},f,WHITE);
        let (ix,iy,iw,ih)=(240.,165.,1440.,828.);
        c.controller_image(geo.x(ix),geo.y(iy),geo.x(ix+iw),geo.y(iy+ih));
        let coords=[(0usize,565.,52.,0i32),(1,407.,52.,0),(2,785.,315.,1),(3,785.,242.,1),(4,785.,279.,1),(5,785.,206.,1),(6,175.,335.,-1),(7,175.,403.,-1),(8,175.,369.,-1),(9,175.,437.,-1),(10,175.,147.,-1),(11,785.,147.,1),(12,175.,283.,-1),(13,785.,437.,1),(14,175.,118.,-1),(15,785.,118.,1)];
        for (i,x,y,side) in coords {let x=geo.x(ix+x*iw/960.);let y=geo.y(iy+y*ih/552.);let label=c.fitted(actions[map[i]],f,geo.s(300.));let width=c.width(&label,f);let left=if side<0{x-width}else if side==0{x-width/2.}else{x};c.text(left,y,&label,f,if target==map[i]{PINK}else{WHITE});add_hit(&mut hits,w,h,left-geo.s(6.),y-geo.s(15.),left+width+geo.s(6.),y+geo.s(15.),MouseHit::PadBind(map[i]));}
        c.text_right(geo.x(ix+175.*iw/960.),geo.y(iy+242.*ih/552.),"Move / Steer",f,WHITE);
        c.text(geo.x(ix+785.*iw/960.),geo.y(iy+394.*ih/552.),"Look / Camera",f,WHITE);
        let focus=format!("F10: View + Menu / LB + RB + View   |   Focus: {} + {}",names[map.iter().position(|&v|v==12).unwrap_or(12)],names[map.iter().position(|&v|v==13).unwrap_or(13)]);c.text(geo.x(40.),geo.y(965.),&focus,f,WHITE);
        }else{
        // Keyboard actions remain editable in the left-hand list.
        let small=(BODY_FACE,geo.px(15.0),400);
        let tabfont=(BODY_FACE,geo.px(20.0),400);
        for (i,(id,label)) in [("classic","Classic PC"),("modern","Standard"),("custom","Custom")].iter().enumerate(){
            let x=x0+i as f32*225.0;
            let active=profile.as_str()==*id;
            c.rect(geo.x(x),geo.y(y0),geo.x(x+213.0),geo.y(y0+42.0),if active {PINK}else{WHITE},if active{0.85}else{0.12},true);
            c.text(geo.x(x+10.0),geo.y(y0+21.0),label,tabfont,if active{INK}else{WHITE});
            add_hit(&mut hits,w,h,geo.x(x),geo.y(y0),geo.x(x+213.0),geo.y(y0+42.0),MouseHit::Profile(i));
        }
        for (i,label) in ["On foot","Driving","Aircraft","Puzzles"].iter().enumerate(){
            let x=x0+i as f32*168.0;
            let active=*context==i;
            c.rect(geo.x(x),geo.y(y0+49.0),geo.x(x+160.0),geo.y(y0+84.0),if active{PINK}else{WHITE},if active{0.75}else{0.10},true);
            c.text(geo.x(x+9.0),geo.y(y0+66.0),label,tabfont,if active{INK}else{WHITE});
            add_hit(&mut hits,w,h,geo.x(x),geo.y(y0+49.0),geo.x(x+160.0),geo.y(y0+84.0),MouseHit::Context(i));
        }
        let sensitivity=void_controls::context_sensitivity(*context);
        let slider_y=y0+104.0;
        let slider_left=x0+250.0;
        let slider_width=320.0;
        let thumb=slider_left+slider_width*mouse_slider_fraction(sensitivity);
        c.text(geo.x(x0+9.0),geo.y(slider_y),"Mouse Sensitivity",tabfont,WHITE);
        c.text_right(geo.x(x0+654.0),geo.y(slider_y),&format!("{sensitivity:.2}x"),small,WHITE);
        c.rect(geo.x(slider_left),geo.y(slider_y-2.0),geo.x(slider_left+slider_width),geo.y(slider_y+2.0),WHITE,0.20,true);
        c.rect(geo.x(slider_left),geo.y(slider_y-2.0),geo.x(thumb),geo.y(slider_y+2.0),PINK,0.85,true);
        c.rect(geo.x(thumb-4.0),geo.y(slider_y-9.0),geo.x(thumb+4.0),geo.y(slider_y+9.0),PINK,1.0,true);
        for step in 0..=32u8 {
            let x=slider_left+slider_width*f32::from(step)/32.0;
            let half=slider_width/64.0;
            add_hit(&mut hits,w,h,geo.x(x-half),geo.y(slider_y-13.0),geo.x(x+half),geo.y(slider_y+13.0),MouseHit::MouseSensitivity(*context,step));
        }
        let offset=38.0+if *context==1 {
            let wanted=void_controls::keyboard_driving_wanted();
            let running=crate::vehicle::keyboard_driving();
            let y=y0+129.0;
            c.rect(geo.x(x0),geo.y(y),geo.x(x0+664.0),geo.y(y+34.0),WHITE,0.09,true);
            let status=if wanted==running{if wanted{"On"}else{"Off"}}else if wanted{"On (restart required)"}else{"Off (restart required)"};
            c.text(geo.x(x0+9.0),geo.y(y+17.0),"Keyboard Driving",tabfont,WHITE);
            c.text_right(geo.x(x0+654.0),geo.y(y+17.0),status,small,if wanted{PINK}else{DIM});
            add_hit(&mut hits,w,h,geo.x(x0),geo.y(y),geo.x(x0+664.0),geo.y(y+34.0),MouseHit::KeyboardDriving);
            let y=y+39.0;
            let enabled=void_controls::vehicle_auto_center();
            c.rect(geo.x(x0),geo.y(y),geo.x(x0+664.0),geo.y(y+34.0),WHITE,0.09,true);
            c.text(geo.x(x0+9.0),geo.y(y+17.0),"Camera Auto-Recenter",tabfont,WHITE);
            c.text_right(geo.x(x0+654.0),geo.y(y+17.0),if enabled{"On"}else{"Off"},small,if enabled{PINK}else{DIM});
            add_hit(&mut hits,w,h,geo.x(x0),geo.y(y),geo.x(x0+664.0),geo.y(y+34.0),MouseHit::CameraRecenter);
            let y=y+38.0;
            let delay=void_controls::void_camera_delay();
            c.text(geo.x(x0+9.0),geo.y(y+15.0),"Recenter Delay",tabfont,if enabled{WHITE}else{DIM});
            c.text_right(geo.x(x0+654.0),geo.y(y+15.0),&format!("{delay:.1} s"),small,if enabled{WHITE}else{DIM});
            let left=x0+250.0;let width=320.0;let cy=y+16.0;
            c.rect(geo.x(left),geo.y(cy-2.0),geo.x(left+width),geo.y(cy+2.0),WHITE,0.20,true);
            let thumb=left+width*delay/10.0;
            c.rect(geo.x(left),geo.y(cy-2.0),geo.x(thumb),geo.y(cy+2.0),if enabled{PINK}else{DIM},0.85,true);
            c.rect(geo.x(thumb-4.0),geo.y(cy-9.0),geo.x(thumb+4.0),geo.y(cy+9.0),if enabled{PINK}else{DIM},1.0,true);
            if enabled {
                for i in 0..=20u8 {
                    let x=left+width*f32::from(i)/20.0;
                    add_hit(&mut hits,w,h,geo.x(x-width/40.0),geo.y(cy-13.0),geo.x(x+width/40.0),geo.y(cy+13.0),MouseHit::CameraDelay(i));
                }
            }
            116.0
        }else if *context==0 {
            // Counts while a gun is aimed on foot.
            let aim=void_controls::aim_sensitivity();
            let y=slider_y+30.0;
            let thumb=slider_left+slider_width*(aim-0.1)/1.9;
            c.text(geo.x(x0+9.0),geo.y(y),"Aim Sensitivity",tabfont,WHITE);
            c.text_right(geo.x(x0+654.0),geo.y(y),&format!("{:.0}%",aim*100.0),small,WHITE);
            c.rect(geo.x(slider_left),geo.y(y-2.0),geo.x(slider_left+slider_width),geo.y(y+2.0),WHITE,0.20,true);
            c.rect(geo.x(slider_left),geo.y(y-2.0),geo.x(thumb),geo.y(y+2.0),PINK,0.85,true);
            c.rect(geo.x(thumb-4.0),geo.y(y-9.0),geo.x(thumb+4.0),geo.y(y+9.0),PINK,1.0,true);
            for step in 0..=38u8 {
                let x=slider_left+slider_width*f32::from(step)/38.0;
                let half=slider_width/76.0;
                add_hit(&mut hits,w,h,geo.x(x-half),geo.y(y-13.0),geo.x(x+half),geo.y(y+13.0),MouseHit::AimSensitivity(step));
            }
            30.0
        }else{0.0};
        let mut named=bindings.clone();
        named.push(("VOID overlay".into(),"F9".into()));named.push(("VOID settings".into(),"F10".into()));
        if *context==1 && void_controls::keyboard_driving_wanted() {
            named.push(("Vehicle fire".into(),"Mouse1".into()));
        }else if *context<3 {
            named.push((["Shoot","Accelerate","Throttle up"][*context].into(),"Mouse1".into()));
            named.push((["Aim","Brake","Throttle down"][*context].into(),"Mouse2".into()));
        }
        // Two columns fit the F10 sidebar. Balance rows above and below the
        // keyboard; include every action, including unbound and numpad keys.
        let split=((named.len()+3)/4*2).min(named.len());
        let top_rows=(split+1)/2;
        let bottom_rows=(named.len()-split+1)/2;
        let row_h=if *context==1{23.0}else{28.0};
        let label_font=(BODY_FACE,geo.px(17.0),400);
        let badge_font=(BODY_FACE,geo.px(15.0),400);
        let ky=y0+99.0+offset+top_rows as f32*row_h+14.0;
        let bottom_y=ky+8.0;
        // Keep the editable binding list, and separate it visually from the preset controls.
        c.outline(geo.x(x0-12.0),geo.y(y0-12.0),geo.x(x0+680.0),geo.y(1000.0),geo.s(2.0),PINK,0.55);
        for (group,start_y) in [(&named[..split],y0+99.0+offset),(&named[split..],bottom_y)] {
            for (i,(label,binding)) in group.iter().enumerate() {
                let x=x0+(i%2) as f32*340.0;
                let y=start_y+(i/2) as f32*row_h;
                let unbound=binding.eq_ignore_ascii_case("(unbound)") || binding.eq_ignore_ascii_case("unbound") || binding.eq_ignore_ascii_case("none");
                let shown=if unbound {"Unbound".to_owned()}else{binding.replace("Mouse1","LMB").replace("Mouse2","RMB")};
                let badge_w=(c.width(&shown,badge_font)/geo.s(1.0)+18.0).clamp(34.0,145.0);
                let label_w=326.0-badge_w-8.0;
                if let Some(row)=BATCH[CONTROL_FIRST..].iter().filter(|f|control_in_context(f.key,*context)).position(|f|f.label.split(" (").next().unwrap_or(f.label)==label.as_str()) {add_hit(&mut hits,w,h,geo.x(x),geo.y(y),geo.x(x+326.0),geo.y(y+row_h),MouseHit::Row(CONTROLS_TAB,row,CONFIRM));}
                let label=c.fitted(label,label_font,geo.s(label_w));
                let bx=x+326.0-badge_w;
                c.text(geo.x(x+2.0),geo.y(y+12.0),&label,label_font,WHITE);
                c.rect(geo.x(bx),geo.y(y+1.0),geo.x(bx+badge_w),geo.y(y+23.0),WHITE,0.07,true);
                c.outline(geo.x(bx),geo.y(y+1.0),geo.x(bx+badge_w),geo.y(y+23.0),geo.s(1.0),if unbound{DIM}else{PINK},0.85);
                let fitted=c.fitted(&shown,badge_font,geo.s(badge_w-10.0));
                let tw=c.width(&fitted,badge_font);
                c.text(geo.x(bx+badge_w/2.0)-tw/2.0,geo.y(y+12.0),&fitted,badge_font,if unbound{DIM}else{WHITE});
            }
        }
        let footer=bottom_y+bottom_rows as f32*row_h+15.0;
        c.text(geo.x(x0),geo.y(footer),"Numpad and unassigned controls remain editable in the list.",small,DIM);
        c.text(geo.x(x0),geo.y(footer+23.0),"Select a binding and press Enter. Esc cancels; Delete clears.",small,DIM);
        }

    } else {
    let (hx0, hx1): (f32, f32) = (1182.0, 1869.0);
    c.rect(geo.x(hx0 - 25.0), geo.y(top - 16.0), geo.x(hx1 + 18.0), geo.y(1000.0), (0x11, 0x11, 0x11), 1.0, true);
    c.outline(geo.x(hx0 - 25.0), geo.y(top - 16.0), geo.x(hx1 + 18.0), geo.y(1000.0), line_t, (0x29, 0x29, 0x29), 1.0);
    let mut hy = top;
    c.text(geo.x(hx0), geo.y(hy + 35.0), &v.help_title, heading_font, WHITE);
    c.rect(geo.x(hx0), geo.y(hy + 63.0), geo.x(hx1), geo.y(hy + 63.0) + line_t, PINK, 0.9, true);
    hy += 109.0;
    let step = 39.0;
    for l in c.wrap(&v.help_text, help_font, geo.s(hx1 - hx0)) {
        c.text(geo.x(hx0), geo.y(hy), &l, help_font, WHITE);
        hy += step;
    }
    if v.options.len() > 1 {
        hy += 18.0;
        c.text(geo.x(hx0), geo.y(hy), &v.words.options, help_strong, WHITE);
        hy += 40.0;
        let room = (((960.0 - hy) / 38.0).floor().max(0.0)) as usize + 1;
        let at = v.choosing.or_else(|| v.options.iter().position(|o| o.1)).unwrap_or(0);
        for (n, (o, current)) in v.options.iter().enumerate().skip((at + 1).saturating_sub(room)) {
            if hy > 960.0 {
                break;
            }
            add_hit(&mut hits,w,h,geo.x(hx0),geo.y(hy-19.0),geo.x(hx1),geo.y(hy+19.0),MouseHit::Option(n));
            if v.choosing == Some(n) {
                c.rect(geo.x(hx0), geo.y(hy - 19.0), geo.x(hx1), geo.y(hy + 19.0), WHITE, 0.25, true);
                c.rect(geo.x(hx0), geo.y(hy - 19.0), geo.x(hx0 + 6.0), geo.y(hy + 19.0), PINK, 0.9, true);
            }
            let font = if *current { help_strong } else { help_font };
            let shown = c.fitted(o, font, geo.s(hx1 - hx0 - 30.0));
            c.text(geo.x(hx0 + 26.0), geo.y(hy), &shown, font, if *current { IVORY } else { WHITE });
            hy += 38.0;
        }
    }
    if !v.notes.is_empty() {
        hy += 18.0;
        for note in &v.notes {
            // A line after a tab: plain help under the pink warning, in white.
            let (warn, plain) = note.split_once('\t').unwrap_or((note.as_str(), ""));
            for (part, ink, f) in [(warn, PINK, (BODY_FACE, geo.px(23.0), 400)), (plain, WHITE, help_font)] {
                for l in c.wrap(part, f, geo.s(hx1 - hx0)) {
                    if hy > 990.0 {
                        break;
                    }
                    c.text(geo.x(hx0), geo.y(hy), &l, f, ink);
                    hy += step;
                }
            }
        }
    }

    }
    // The foot: what the menu says, and the buttons.
    let foot_mid = geo.y(1036.0);
    let foot_px = geo.px(30.0);
    let mut right = geo.x(1884.0);
    for (word, key) in v.words.buttons.iter().rev() {
        let old_right=right;
        right = foot_button(&mut c, geo, right, foot_mid, word, *key, v.pad, foot_px);
        let action=match *key {'Y'=>RESET_ALL,'X'=>RESET,'T'=>NEXT_PAGE,'A'=>CONFIRM,_=>BACK};
        add_hit(&mut hits,w,h,right,foot_mid-geo.s(24.0),old_right,foot_mid+geo.s(24.0),MouseHit::Action(action));
        right -= geo.s(36.0);
    }
    if let Some(note) = &v.foot_note {
        let f = (BODY_FACE, geo.px(24.0), 400);
        let beside = right - geo.x(33.0);
        let (mid, room) = if c.width(note, f) <= beside { (foot_mid, beside) } else { (geo.y(990.0), geo.s(1851.0)) };
        let note = c.fitted(note, f, room);
        c.text(geo.x(33.0), mid, &note, f, PINK);
    }

    // Reset the tab? Over all of it.
    if v.ask_reset {
        hits.clear();
        c.rect(0.0, 0.0, w as f32, h as f32, (0x08, 0x08, 0x08), 1.0, true);
        let big = (HEAD_FACE, geo.px(80.0), 400);
        let mut yy = 448.0;
        for l in c.wrap(&v.words.reset_title, big, geo.s(900.0)) {
            c.text(geo.x(480.0), geo.y(yy), &l, big, WHITE);
            yy += 86.0;
        }
        let ly = yy - 86.0 + 53.0;
        c.gradient(geo.x(480.0), geo.y(ly), geo.x(1130.0), geo.y(ly) + geo.s(2.0).max(1.0), PINK, mix_rgb(PINK, (0x08, 0x08, 0x08), 0.8));
        let mut ty = ly + 45.0;
        for l in c.wrap(&v.words.reset_text, help_font, geo.s(620.0)) {
            c.text(geo.x(480.0), geo.y(ty), &l, help_font, WHITE);
            ty += 39.0;
        }
        let mut right = geo.x(1884.0);
        let no_right=right;
        right = foot_button(&mut c, geo, right, foot_mid, &v.words.no, 'B', v.pad, foot_px);
        add_hit(&mut hits,w,h,right,foot_mid-geo.s(24.0),no_right,foot_mid+geo.s(24.0),MouseHit::Action(BACK));
        right -= geo.s(36.0);
        let yes_left=foot_button(&mut c, geo, right, foot_mid, &v.words.yes, 'A', v.pad, foot_px);
        add_hit(&mut hits,w,h,yes_left,foot_mid-geo.s(24.0),right,foot_mid+geo.s(24.0),MouseHit::Action(CONFIRM));
    }
    let pixels=c.finish();
    if let Some(generation)=generation { let mut m=mouse_hits();if m.generation==generation {m.rects=hits;} }
    Some((w, h, pixels))
}

// Dedicated narrow layout; the rest of the game remains transparent.
fn paint_quick(v:&View,w:u32,h:u32,generation:Option<u64>)->Option<(u32,u32,Vec<[u8;4]>)>{
    let mut c=Canvas::new(w,h,v.chinese)?;let mut hits=Vec::new();
    c.px().fill(0);let width=(w as f32*0.12).max(180.0).min(w as f32);let x=w as f32-width;let right=w as f32-8.0;let k=(h as f32/1080.0).clamp(0.65,1.6);let top=h as f32*0.25;let bottom=h as f32*0.825;let font=(BODY_FACE,(15.0*k) as u32,400);let bold=(BODY_FACE,(17.0*k) as u32,600);
    c.rect(x,top,w as f32,bottom,(8,8,8),0.96,true);for yy in top as u32..bottom as u32 {for xx in x as u32..w {if (xx.wrapping_mul(73856093)^yy.wrapping_mul(19349663))%997==0 {c.rect(xx as f32,yy as f32,xx as f32+1.0,yy as f32+1.0,(85,85,85),1.0,true);}}}c.outline(x,top,w as f32-1.0,bottom,1.5,WHITE,0.7);
    c.text(x+10.0,top+22.0*k,concat!("VOID ", env!("VOID_RELEASE_VERSION")),bold,WHITE);c.text(x+10.0,top+50.0*k,"FULLSCREEN F10",font,WHITE);add_hit(&mut hits,w,h,x,top+30.0*k,right,top+65.0*k,MouseHit::Layout);
    let mut y=top+75.0*k;for (i,name) in v.tabs.iter().enumerate(){let active=i==v.tab;c.rect(x+6.0,y,right,y+24.0*k,if active{WHITE}else{(30,30,35)},1.0,true);let label=c.fitted(name,font,width-20.0);c.text(x+10.0,y+12.0*k,&label,font,if active{INK}else{WHITE});add_hit(&mut hits,w,h,x,y,right,y+24.0*k,MouseHit::Tab(i));y+=27.0*k;}
    let row_h=42.0*k;let available=((bottom-y-42.0*k)/row_h).floor().max(1.0) as usize;let first=v.picked.saturating_sub(available.saturating_sub(1));let mut row=0usize;
    for (i,line) in v.lines.iter().enumerate(){let index=row;if matches!(line,Line::Row{..}){row+=1;}if i<first||i>=first+available||(i+1==first+available&&matches!(line,Line::Heading(_))){continue}match line{Line::Heading(t)=>{let t=c.fitted(t,bold,width-20.0);c.text(x+10.0,y+15.0*k,&t,bold,WHITE);},Line::Row{label,value,dim,..}=>{let selected=i==v.picked;c.rect(x+6.0,y,right,y+row_h-3.0,if selected{(52,52,58)}else{(20,20,24)},1.0,true);let label=c.fitted(label,font,width-20.0);c.text(x+10.0,y+11.0*k,&label,font,if *dim{DIM}else{WHITE});let short=value.split_once(" > ").filter(|_|c.width(value,font)>width-60.0).map(|(a,_)|format!("{a})"));let value=c.fitted(short.as_deref().unwrap_or(value),font,width-60.0);c.text(x+28.0,y+28.0*k,&value,font,WHITE);c.text(x+10.0,y+28.0*k,"<",font,WHITE);c.text(right-12.0,y+28.0*k,">",font,WHITE);add_hit(&mut hits,w,h,x,y,right,y+20.0*k,MouseHit::Row(v.tab,index,CONFIRM));add_hit(&mut hits,w,h,x,y+20.0*k,x+27.0,y+row_h,MouseHit::Row(v.tab,index,LEFT));add_hit(&mut hits,w,h,right-25.0,y+20.0*k,right,y+row_h,MouseHit::Row(v.tab,index,RIGHT));}}y+=row_h;}
    c.text(x+10.0,bottom-18.0*k,"ESC / Back",font,WHITE);add_hit(&mut hits,w,h,x,bottom-35.0*k,right,bottom,MouseHit::Action(BACK));
    let mut pixels=c.finish();for yy in 0..h as usize{for xx in 0..if yy<(top as usize)||yy>=(bottom as usize){w as usize}else{x as usize}{pixels[yy*w as usize+xx]=[0,0,0,0];}}if let Some(generation)=generation{let mut m=mouse_hits();if m.generation==generation{m.rects=hits;}}Some((w,h,pixels))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(ask_reset: bool) -> View {
        let row = |label: &str, control| Line::Row {
            label: label.into(),
            description: "Example".into(),
            value: "b".into(),
            values: vec!["a".into(), "b".into()],
            control,
            dim: false,
            pending: true,
        };
        View {
            quick: false,
            chinese: false,
            title: "LARP SETTINGS".into(),
            tabs: (0..7).map(|i| format!("TAB NUMBER {i}")).collect(),
            tab: 5,
            lines: vec![Line::Heading("H".into()), row("one", Control::Choice), row("two", Control::Switch(true))],
            picked: 1,
            diagram: None,
            help_title: "T".into(),
            help_text: "some help text that wraps".into(),
            options: vec![("a".into(), true), ("b".into(), false)],
            choosing: None,
            notes: vec!["note\tplain".into()],
            foot_note: Some("pending".into()),
            pad: false,
            ask_reset,
            see: 20,
            text: 1.0,
            words: Words {
                options: "Options".into(),
                buttons: [('Y', "RESET ALL"), ('X', "RESET"), ('T', "TAB"), ('A', "SELECT"), ('B', "BACK")].map(|(k, w)| (w.to_owned(), k)),
                reset_title: "RESET?".into(),
                reset_text: "text".into(),
                yes: "YES".into(),
                no: "NO".into(),
            },
        }
    }

    #[test]
    fn paints() {
        for ask in [false, true] {
            let (w, h, px) = paint(&sample(ask), 1280, 720).expect("painted");
            assert_eq!(px.len(), (w * h) as usize);
            assert!(px.iter().any(|p| p[3] == 255));
        }
        // The background is see-through.
        let (_, _, px) = paint(&sample(false), 1280, 720).unwrap();
        assert!(px.iter().any(|p| p[3] == 204));
    }

    /// A picture of the look in `LARP_MENU_SHOT` (a .ppm file), to compare with Darner's.
    #[test]
    #[ignore = "writes a picture; run with LARP_MENU_SHOT"]
    fn look_picture() {
        let Some(path) = std::env::var_os("LARP_MENU_SHOT") else { return };
        let (w, h, px) = paint(&sample(false), 1920, 1080).unwrap();
        let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
        for p in px {
            ppm.extend_from_slice(&p[..3]);
        }
        std::fs::write(path, ppm).unwrap();
    }
}
