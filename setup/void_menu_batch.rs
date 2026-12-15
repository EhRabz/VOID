// VOID batch controls; live application only through supported rendering APIs.
struct BatchField {
    key: &'static str,
    label: &'static str,
    choices: &'static [&'static str],
    default: usize,
    switch: bool,
    optional: bool,
    description: &'static str,
}
use crate::modules::gameinput::mouse as void_controls;
const CONTROL_FIRST: usize = 23;
const BATCH: &[BatchField] = &[
    BatchField { key: "profile", label: "Console profile", choices: &["series-s", "series-x"], default: 1, switch: false, optional: false, description: "Selects the console hardware profile." },
    BatchField { key: "LARP_RESOLUTION", label: "Resolution", choices: &["1280x720", "1920x1080", "2560x1440", "3840x2160"], default: 2, switch: false, optional: false, description: "Final displayed resolution." },
    BatchField { key: "LARP_DISPLAY_MODE", label: "Display mode", choices: &["borderless", "windowed"], default: 0, switch: false, optional: false, description: "Controls the game window style." },
    BatchField { key: "LARP_FRAME_RATE", label: "FPS cap", choices: &["30", "60", "unlimited"], default: 2, switch: false, optional: false, description: "Limits the requested game frame rate." },
    BatchField { key: "LARP_SKIP_INTRO", label: "Skip intro", choices: &["0", "1"], default: 1, switch: true, optional: false, description: "Skips introductory movies." },
    BatchField { key: "LARP_UPSCALER", label: "Upscaler", choices: &["dlss", "fsr", "dittosr", "off"], default: 0, switch: false, optional: false, description: "Reconstructs the image from fewer pixels." },
    BatchField { key: "LARP_UPSCALER_SCALE", label: "Upscaler mode", choices: &["quality", "balanced", "performance", "ultra performance"], default: 0, switch: false, optional: false, description: "Changes internal render resolution and GPU load." },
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
fn batch_live(i:usize)->bool { if i>=CONTROL_FIRST{return true;} match i {5=>larp_gpu::dlss::void_can_live(),6=>larp_gpu::dlss::void_can_live()&&larp_gpu::dlss::void_upscaler()!=Some("off"),7=>larp_gpu::dlss::void_can_preset(),21|22=>true,_=>false} }
fn batch_apply(i:usize,v:&str)->bool {
    match i { 5=>larp_gpu::dlss::void_live_upscaler(v),6=>batch_scale(v).is_some_and(larp_gpu::dlss::void_live_scale),7=>larp_gpu::dlss::void_live_preset(match v {"J"=>10,"K"=>11,"L"=>12,"M"=>13,_=>0}),
        21=>{if v=="off"{let _=larp_gpu::dlssfg::ask(0);return true;}let n=match v {"dlss"=>1,"fsr"=>2,"mvfg"=>3,"ditto"=>4,_=>return false};larp_gpu::dlssfg::ask_generator(Some(n));true},
        22=>{let n=match v {"off"=>0,"2x"=>1,"3x"=>2,"4x"=>3,"5x"=>4,"6x"=>5,_=>return false};let _=larp_gpu::dlssfg::ask(n);true},_=>false }
}
fn batch_running(i: usize) -> String {
    if i>=CONTROL_FIRST{return void_controls::format_binding(BATCH[i].key);}
    let live=match i {5=>larp_gpu::dlss::void_upscaler().map(str::to_owned),6=>larp_gpu::dlss::void_scale().and_then(batch_scale_name).map(str::to_owned),7=>larp_gpu::dlss::void_active_preset(),
        21=>larp_gpu::dlssfg::running().map(|g|match g {larp_gpu::dlssfg::Generator::Dlss=>"dlss",larp_gpu::dlssfg::Generator::Fsr=>"fsr",larp_gpu::dlssfg::Generator::Mvfg=>"mvfg",larp_gpu::dlssfg::Generator::Ditto=>"ditto"}.to_owned()),
        22=>Some(match larp_gpu::dlssfg::generated_each(){0=>"off".to_owned(),n=>format!("{}x",n+1)}),_=>None};
    if let Some(v)=live{return v;}
    let f = &BATCH[i];
    if f.key == "profile" { return if crate::console::current() == crate::console::Console::SeriesS { "series-s" } else { "series-x" }.to_owned(); }
    if f.optional { return if std::env::var_os(f.key).is_some_and(|v| !v.is_empty()) { "1" } else { "0" }.to_owned(); }
    std::env::var(f.key).unwrap_or_else(|_| f.choices[f.default].to_owned())
}
fn batch_locked()->bool { std::env::var("VOID_SETTINGS_LOCKED").as_deref()==Ok("1") }
fn batch_read() -> std::collections::BTreeMap<String, String> {
    let mut map: std::collections::BTreeMap<String, String> = BATCH.iter().enumerate().take(CONTROL_FIRST).map(|(i,f)| (f.key.to_owned(), if i==21||i==22 {std::env::var(f.key).unwrap_or_else(|_|f.choices[f.default].to_owned())}else{batch_running(i)})).collect();
    if batch_locked(){return map;}
    if let Some(raw) = batch_path().and_then(|p| std::fs::read_to_string(p).ok()) {
        for line in raw.lines() {
            if let Some((k,v))=line.split_once('=') { if map.contains_key(k) && !v.is_empty() { map.insert(k.to_owned(), v.to_owned()); } }
        }
    }
    map
}
fn batch_choices(i: usize, map: &std::collections::BTreeMap<String, String>) -> Vec<String> {
    let f=&BATCH[i]; let mut out:Vec<String>=f.choices.iter().map(|v|v.to_string()).collect();
    if let Some(v)=map.get(f.key) { if !out.contains(v) {out.push(v.clone());} }
    if i==22 && map.get("LARP_FRAME_GENERATOR").is_some_and(|v|v=="off"){return vec!["off".to_owned()];}
    out
}
fn batch_value(i:usize,map:&std::collections::BTreeMap<String,String>)->String {
    if i>=CONTROL_FIRST{return batch_running(i);}
    let f=&BATCH[i];map.get(f.key).cloned().unwrap_or_else(||f.choices[f.default].to_owned())
}
fn batch_name(i:usize,v:&str)->String {
    if BATCH[i].switch {return if v=="1" {"On"}else{"Off"}.to_owned();}
    match v {"series-s"=>"Series S".into(),"series-x"=>"Series X".into(),"dlss"=>"DLSS".into(),"fsr"=>"FSR".into(),"streamline"=>"Streamline".into(),"mvfg"=>"MVFG".into(),"ditto"|"dittosr"=>"DittoSR".into(),"off"=>"Off".into(),_=>v.to_owned()}
}
fn batch_label(i:usize,v:&str,map:&std::collections::BTreeMap<String,String>,details:bool)->String {
    let base=batch_name(i,v);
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
    if batch_locked(){s.menu.note=Some("Forge capture: settings locked for a consistent benchmark.".into());return;}
    if i>=CONTROL_FIRST {if to==0 {menu::void_begin_rebind(s,i-CONTROL_FIRST);} else {batch_reset(s,&[Item::Batch(i)]);}return;}
    let mut map=batch_read();let choices=batch_choices(i,&map);
    if let Some(v)=choices.get(to){
        if BATCH[i].key=="LARP_MFG_UNLOCKER" && v=="1" && std::env::var("VOID_MFG_INSTALLED").as_deref()!=Ok("1") {s.menu.note=Some("Install MFG Unlocker in the VOID launcher first.".into());return;}
        if i==22&&v!="off"&&map.get("LARP_FRAME_GENERATOR").is_some_and(|v|v=="off"){s.menu.note=Some("Choose a frame generator before setting a multiplier.".into());return;}
        map.insert(BATCH[i].key.to_owned(),v.clone());if i==21&&v=="off"{map.insert("LARP_FRAME_GENERATION".into(),"off".into());}if batch_write(s,&map)&&batch_apply(i,v){s.menu.note=Some("Saved. Live change requested; applies at a safe render boundary.".into());}}
}
fn batch_reset(s:&mut State,items:&[Item]) {
    if batch_locked(){s.menu.note=Some("Forge capture: settings locked for a consistent benchmark.".into());return;}
    if items.iter().all(|item|{let Item::Batch(i)=*item;i>=CONTROL_FIRST}) {
        if items.len()>1 {s.menu.note=Some(match void_controls::void_reset_custom(){Ok(_)=>"Custom reset to Classic PC.".into(),Err(e)=>format!("Could not save bindings: {e}")});return;}
        let mut edit=void_controls::ControlsImport::default();edit.profile=Some(void_controls::Profile::Custom);
        for item in items {let Item::Batch(i)=*item;let meta=void_controls::CONTROLS[i-CONTROL_FIRST];if let Some(value)=void_controls::clean_binding(void_controls::void_classic_binding(meta.key)){edit.binds.push((meta.key,value));}}
        s.menu.note=Some(match void_controls::import_controls(&edit){Ok(_)=>"Default bindings restored and saved.".into(),Err(e)=>format!("Could not save bindings: {e}")});return;
    }
    let mut map=batch_read();for item in items {let Item::Batch(i)=*item;let f=&BATCH[i];map.insert(f.key.to_owned(),f.choices[f.default].into());}
    if map.get("LARP_FRAME_GENERATOR").is_some_and(|v|v=="off"){map.insert("LARP_FRAME_GENERATION".into(),"off".into());}
    if batch_write(s,&map) {
        for item in items {let Item::Batch(i)=*item;if batch_live(i){let _=batch_apply(i,&batch_value(i,&map));}}
        s.menu.note=Some("Defaults saved. Supported upscaling and FG changes requested; other changes need restart.".into());
    }
}
static VOID_CONTROL_CONTEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
fn control_context()->usize {VOID_CONTROL_CONTEXT.load(std::sync::atomic::Ordering::Relaxed)}
fn control_in_context(k:&str,context:usize)->bool {
    if k.starts_with("flight_") {return context==2;}
    if ["handbrake","horn","radio_wheel","headlights"].contains(&k) {return context==1;}
    if ["left_stick_drag","right_stick_drag","right_stick_mouse"].contains(&k) {return context==3;}
    if ["menu","pause","map","confirm","cancel","view","dpad_up","dpad_down","dpad_left","dpad_right"].contains(&k) {return true;}
    context==0 || context==1 && ["move_up","move_down","move_left","move_right","enter_vehicle","look_behind","shoot_key","aim_key"].contains(&k)
}
fn tabs(_s:&State)->Vec<Tab> {
    let section=|title, ids:&[usize]| Section{title,items:ids.iter().map(|&i|Item::Batch(i)).collect()};
    vec![Tab{name:"Display",sections:vec![section("Output",&[0,1,2,3]),section("Startup",&[4])]},
         Tab{name:"Performance",sections:vec![section("Upscaling",&[5,6,7]),section("Frames",&[21,22,8,9,20]),section("Memory & CPU",&[10,11,12,13,14,15,16,17,18,19])]},
         Tab{name:"Controls",sections:vec![section("Keyboard & mouse",&(CONTROL_FIRST..BATCH.len()).filter(|&i|control_in_context(BATCH[i].key,control_context())).collect::<Vec<_>>())]}]
}
