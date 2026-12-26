//! VOID App Maker core: registry model, validation, menu navigation and the
//! validated command set. Pure logic with no title, GPU or OS dependency, so
//! it unit-tests on any host; `void_phone` is the only title-facing layer.
//!
//! Registry format (written by the launcher, `%LOCALAPPDATA%/VOID/apps`):
//! either the legacy top-level array of drafts, or
//! `{ "version": 2, "generation": <u64>, "apps": [ <draft>, ... ] }` where a
//! draft is `{ id, native_id, name, icon, icon_key, menu }` and `menu` is a
//! JSON string of pages (the editor's existing shape) or a pages array.
//!
//! Commands are never taken from arbitrary script text. A row executes only
//! if it carries an explicit `command` object from the whitelist below, or a
//! `-- void-app-command:` marker naming a whitelisted preset with in-range
//! parameters. Everything else reports `Unsupported` to the phone UI.

pub const MAX_APPS: usize = 12;
pub const MAX_PAGES: usize = 256;
pub const MAX_ROWS_PER_PAGE: usize = 24;
pub const MAX_NAME_CHARS: usize = 24;
pub const MAX_LABEL_CHARS: usize = 36;
/// Native ids live in the `0x564F_xxxx` ("VO..") space the 1.2.0 probe used,
/// clear of the stock app ids observed so far. Uniqueness within the
/// registry is enforced here; the launcher persists the assigned id.
pub const NATIVE_ID_PREFIX: u32 = 0x564F_0000;

#[derive(Clone, Debug, PartialEq)]
pub enum NativeArg { Player, Vehicle, Cell(u64) }

/// Standalone title-update actions (no script interpreter or external mod).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TrainerAction {
    WorldGravity(f32),
    PlayerAlpha(u8),
    VehicleAlpha(u8),
    VehicleStop,
    VehicleGravity(f32),
    VehicleRefuel,
    SetWaypoint([f32; 3]),
    ClearWaypoint,
    ClockRate(u32),
    NoclipToggle(f32),
    NoclipOff,
    WaypointTeleport,
    RemovePlayerOuterwear,
    RemovePlayerAllClothing,
    RemoveNearbyOuterwear(f32),
    RemoveNearbyAllClothing(f32),
    SpawnVehicle(u64),
    SpawnNpc { model: u64, distance: f32 },
    SpawnProp { model: u64, distance: f32, dynamic: bool },
    GiveItem { hash: u32, quantity: u32 },
    GiveWeapon { hash: u32, ammo: u32, equip: bool },
    GiveAmmo { hash: u32, quantity: u32 },
    /// An option of the native engine's trainer, by its name in [`FEATURES`]. `value`: for a switch 0 flips it, 1 is on and 2 is off;
    /// for a pick it is the pick's number; else 0.
    Feature { key: &'static str, value: u8 },
    /// One of the native engine's sets of weapons: basic, police, SWAT, heavy.
    Loadout(u8),
}

/// What an option of the native engine's trainer is asked with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeatureKind {
    /// "toggle", "on" or "off".
    Switch,
    /// Nothing: it runs once.
    Once,
    /// The number of a pick, below this many.
    Pick(u8),
}

/// The options of the native engine's trainer that a row can carry (`VOID::TRAINER_OPTION_<name>`). The launcher's list is the same
/// (`app-trainer-options.ts`); Classic has none of them and says so.
pub const FEATURES: &[(&str, FeatureKind)] = &[
    ("invincible", FeatureKind::Switch),
    ("heal", FeatureKind::Once),
    ("infinite_stamina", FeatureKind::Switch),
    ("no_ragdoll", FeatureKind::Switch),
    ("no_fall_damage", FeatureKind::Switch),
    ("infinite_focus", FeatureKind::Switch),
    ("fast_regen", FeatureKind::Switch),
    ("bulletproof", FeatureKind::Switch),
    ("fireproof", FeatureKind::Switch),
    ("explosion_proof", FeatureKind::Switch),
    ("stagger_proof", FeatureKind::Switch),
    ("never_drown", FeatureKind::Switch),
    ("super_strength", FeatureKind::Switch),
    ("see_through", FeatureKind::Switch),
    ("invisible", FeatureKind::Switch),
    ("noclip", FeatureKind::Switch),
    ("fly", FeatureKind::Switch),
    ("all_off", FeatureKind::Once),
    ("infinite_ammo", FeatureKind::Switch),
    ("one_hit_kill", FeatureKind::Switch),
    ("more_damage", FeatureKind::Switch),
    ("fire_ammo", FeatureKind::Switch),
    ("explosive_ammo", FeatureKind::Switch),
    ("no_weapon_wear", FeatureKind::Switch),
    ("clean_weapon", FeatureKind::Once),
    ("fix_vehicle", FeatureKind::Once),
    ("flip", FeatureKind::Once),
    ("auto_flip", FeatureKind::Switch),
    ("boost", FeatureKind::Once),
    ("stop_vehicle", FeatureKind::Once),
    ("freeze_vehicle", FeatureKind::Switch),
    ("refuel", FeatureKind::Once),
    ("make_filthy", FeatureKind::Once),
    ("invincible_vehicle", FeatureKind::Switch),
    ("auto_repair", FeatureKind::Switch),
    ("no_dents", FeatureKind::Switch),
    ("tyres_never_burst", FeatureKind::Switch),
    ("always_clean", FeatureKind::Switch),
    ("infinite_fuel", FeatureKind::Switch),
    ("unlimited_nitrous", FeatureKind::Switch),
    ("engine", FeatureKind::Once),
    ("lights", FeatureKind::Once),
    ("doors", FeatureKind::Once),
    ("hazards", FeatureKind::Once),
    ("sirens", FeatureKind::Once),
    ("lock_vehicle", FeatureKind::Once),
    ("neon", FeatureKind::Switch),
    ("invisible_vehicle", FeatureKind::Switch),
    ("seatbelt", FeatureKind::Switch),
    ("radio_next", FeatureKind::Once),
    ("remove_tracker", FeatureKind::Once),
    ("clear_wanted", FeatureKind::Once),
    ("wanted_up", FeatureKind::Once),
    ("max_wanted", FeatureKind::Once),
    ("never_wanted", FeatureKind::Switch),
    ("police_ignore", FeatureKind::Switch),
    ("everyone_ignores", FeatureKind::Switch),
    ("no_random_police", FeatureKind::Switch),
    ("suspect_up", FeatureKind::Once),
    ("suspect_down", FeatureKind::Once),
    ("lock_suspect_stars", FeatureKind::Switch),
    ("time_of_day", FeatureKind::Pick(9)),
    ("sync_clock", FeatureKind::Switch),
    ("weather", FeatureKind::Pick(13)),
    ("weather_rain", FeatureKind::Pick(11)),
    ("wind", FeatureKind::Pick(11)),
    ("weather_cycle", FeatureKind::Pick(6)),
    ("waves", FeatureKind::Pick(14)),
    ("sea_level", FeatureKind::Pick(25)),
    ("no_people", FeatureKind::Switch),
    ("no_traffic", FeatureKind::Switch),
    ("keep_area_clear", FeatureKind::Switch),
    ("reveal_map", FeatureKind::Once),
    ("nuke_waypoint", FeatureKind::Once),
    ("waypoint", FeatureKind::Once),
    ("auto_waypoint", FeatureKind::Switch),
    ("objective", FeatureKind::Once),
    ("nearest_road", FeatureKind::Once),
    ("nearest_vehicle", FeatureKind::Once),
    ("forward_5", FeatureKind::Once),
    ("go_back", FeatureKind::Once),
    ("save_position", FeatureKind::Once),
    ("load_position", FeatureKind::Once),
    ("add_cash_10k", FeatureKind::Once),
    ("add_cash_100k", FeatureKind::Once),
    ("add_cash_1m", FeatureKind::Once),
    ("switch_character", FeatureKind::Once),
    ("jason_profile", FeatureKind::Pick(5)),
    ("lucia_profile", FeatureKind::Pick(5)),
    ("wet_all", FeatureKind::Once),
    ("wet_skin", FeatureKind::Once),
    ("wet_hair", FeatureKind::Once),
    ("wet_clothes", FeatureKind::Once),
    ("dry_off", FeatureKind::Once),
    ("hide_me", FeatureKind::Switch),
    ("free_camera", FeatureKind::Switch),
    ("hide_hud", FeatureKind::Switch),
    ("night_vision", FeatureKind::Switch),
    ("screen_look_next", FeatureKind::Once),
    ("skip_cutscenes", FeatureKind::Switch),
    ("auto_skip_fail", FeatureKind::Switch),
];
/// How many sets of weapons there are.
pub const LOADOUT_COUNT: u8 = 4;

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Notify(String),
    SetTime {
        hour: u8,
        minute: u8,
        second: u8,
    },
    FreezeTime(bool),
    /// Weather type name (joaat input, e.g. "CLEAR"); validated charset.
    SetWeather(String),
    ClearWeather,
    Heal,
    RepairVehicle,
    CleanVehicle,
    ClearWanted,
    SetWanted(u8),
    GodMode(bool),
    TeleportWaypoint,
    Trainer(TrainerAction),
    Native { name: &'static str, args: Vec<NativeArg> },
}

impl Command {
    pub fn describe(&self) -> String {
        match self {
            Command::Notify(m) => format!("notify: {m}"),
            Command::SetTime {
                hour,
                minute,
                second,
            } => {
                format!("set time {hour:02}:{minute:02}:{second:02}")
            }
            Command::FreezeTime(b) => format!("freeze time = {b}"),
            Command::SetWeather(w) => format!("set weather {w}"),
            Command::ClearWeather => "clear weather override".into(),
            Command::Heal => "restore player health".into(),
            Command::RepairVehicle => "repair current vehicle".into(),
            Command::CleanVehicle => "clean current vehicle".into(),
            Command::ClearWanted => "clear wanted level".into(),
            Command::SetWanted(n) => format!("set wanted level {n}"),
            Command::GodMode(b) => format!("god mode = {b}"),
            Command::TeleportWaypoint => "teleport to waypoint".into(),
            Command::Trainer(action) => format!("Trainer: {action:?}"),
            Command::Native { name, .. } => (*name).into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    Folder,
    Back,
    Command,
    Toggle,
    Numeric,
    /// Editor row kinds that carry no validated command.
    Unsupported,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub label: String,
    pub kind: RowKind,
    pub target: String,
    pub command: Option<Command>,
    pub confirm: bool,
    pub toggle: bool,
    pub value: i32,
    pub min: i32,
    pub max: i32,
    pub step: i32,
    /// Why a row cannot execute, shown in-phone instead of failing silently.
    pub unsupported_reason: Option<String>,
}

impl Row {
    fn unsupported(label: String, reason: &str) -> Self {
        Row {
            label,
            kind: RowKind::Unsupported,
            target: String::new(),
            command: None,
            confirm: false,
            toggle: false,
            value: 0,
            min: 0,
            max: 0,
            step: 1,
            unsupported_reason: Some(reason.to_string()),
        }
    }
    pub fn display_label(&self) -> String {
        match self.kind {
            RowKind::Toggle => format!(
                "{}  [{}]",
                self.label,
                if self.toggle { "ON" } else { "OFF" }
            ),
            RowKind::Numeric => format!("{}  < {} >", self.label, self.value),
            RowKind::Folder => format!("{}  >", self.label),
            _ => self.label.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub id: String,
    pub title: String,
    pub rows: Vec<Row>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AppDef {
    /// Persistent launcher-assigned id (stable across renames/reorders).
    pub id: String,
    /// Persistent title-facing id, unique within the registry.
    pub native_id: u32,
    pub name: String,
    /// SHA-256 hex of the normalized icon, "" for the default icon.
    pub icon_key: String,
    pub pages: Vec<Page>,
    /// A program of this PC shown on the phone in place of a menu.
    pub exe: Option<ExeApp>,
}

/// A Windows program an app stands for (`larp_hle::phone_exe` runs it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExeApp {
    /// Full path of the `.exe`, on a drive of this PC.
    pub path: String,
    /// Arguments as typed; never given to a shell.
    pub args: String,
    /// Size of the program's contents on the phone, in percent.
    pub zoom: u16,
    /// Ask the program to close when the phone leaves it.
    pub close_on_leave: bool,
    /// Shown in a wide window over the game, not on the phone.
    pub sideways: bool,
}

pub const MAX_EXE_PATH: usize = 1024;
pub const MAX_EXE_ARGS: usize = 1024;

/// The `exe` object of a draft: `{ path, args, zoom, close_on_leave,
/// sideways }`.
fn parse_exe(value: &Json) -> Result<ExeApp, String> {
    let text = |key: &str| value.get(key).and_then(Json::as_str).unwrap_or("").trim().to_string();
    let path = text("path");
    let b = path.as_bytes();
    if path.is_empty() {
        return Err("choose an .exe in App Maker".into());
    }
    if b.len() < 7 || !b[0].is_ascii_alphabetic() || b[1] != b':' || !matches!(b[2], b'\\' | b'/') {
        return Err("the program must be on a drive of this PC".into());
    }
    if path.chars().count() > MAX_EXE_PATH
        || path.chars().any(|c| c.is_control() || matches!(c, '"' | '<' | '>' | '|' | '?' | '*'))
        || path[2..].contains(':')
        || path.split(['\\', '/']).any(|part| part == "..")
    {
        return Err("the program's path is not valid".into());
    }
    if !path.to_ascii_lowercase().ends_with(".exe") {
        return Err("only .exe programs can be opened".into());
    }
    let args = text("args");
    if args.chars().count() > MAX_EXE_ARGS || args.chars().any(char::is_control) {
        return Err("the program's arguments are not valid".into());
    }
    let zoom = value.get("zoom").and_then(Json::as_i64).unwrap_or(125).clamp(75, 250) as u16;
    let close_on_leave = value.get("close_on_leave").and_then(Json::as_bool).unwrap_or(false);
    let sideways = value.get("sideways").and_then(Json::as_bool).unwrap_or(false);
    Ok(ExeApp { path, args, zoom, close_on_leave, sideways })
}

impl AppDef {
    pub fn home_page(&self) -> &Page {
        self.pages
            .iter()
            .find(|p| p.id == "home")
            .unwrap_or(&self.pages[0])
    }
    pub fn page(&self, id: &str) -> Option<&Page> {
        self.pages.iter().find(|p| p.id == id)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Registry {
    pub generation: u64,
    pub apps: Vec<AppDef>,
    /// Non-fatal problems (dropped apps/rows), surfaced in logs and the ack.
    pub warnings: Vec<String>,
}

impl Registry {
    pub fn app_by_native(&self, native_id: u32) -> Option<&AppDef> {
        self.apps.iter().find(|a| a.native_id == native_id)
    }
}

/// Deterministic native id for a persistent app id, salted until unique.
pub fn native_id_for(id: &str, taken: &[u32]) -> u32 {
    for salt in 0u32.. {
        let mut h: u32 = 0x811C_9DC5 ^ salt.wrapping_mul(0x0100_0193);
        for b in id.bytes() {
            h ^= u32::from(b);
            h = h.wrapping_mul(0x0100_0193);
        }
        let candidate = NATIVE_ID_PREFIX | (h & 0xFFFF);
        if candidate != NATIVE_ID_PREFIX && !taken.contains(&candidate) {
            return candidate;
        }
    }
    unreachable!()
}

fn clamp_chars(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

fn valid_weather_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 32
        && s.bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
}

/// Whitelisted preset markers from the editor's command picker. `values` are
/// the picker's string parameters; every one is range-checked here.
pub fn weather_hash(value: &str) -> u32 {
    let mut h = 0u32;
    for c in value.bytes() {
        h = h.wrapping_add(u32::from(c.to_ascii_lowercase()));
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h.wrapping_add(h << 15)
}

fn parse_native(name: &str, values: &[String]) -> Result<Command, String> {
    let spec = crate::phone_native_catalog::native_spec(name)
        .filter(|s| !s.internal)
        .ok_or_else(|| format!("{name} is not in VOID's validated command set"))?;
    let types: Vec<_> = spec.sig.split("->").next().unwrap_or("").split(',')
        .filter(|t| !t.is_empty()).collect();
    if types.len() != values.len() { return Err(format!("{name}: expected {} parameters", types.len())); }
    let mut args = Vec::new();
    for (i, (kind, val)) in types.iter().zip(values).enumerate() {
        let v = val.trim();
        let bad = || format!("{name}: invalid parameter {} ({kind})", i+1);
        args.push(match *kind {
            "h" => match v {
                "player" if !name.starts_with("VEHICLE::") => NativeArg::Player,
                "vehicle" if name.starts_with("VEHICLE::") || name.starts_with("ENTITY::") => NativeArg::Vehicle,
                _ => return Err(bad()),
            },
            "b" => NativeArg::Cell(match v { "true" => 1, "false" => 0, _ => return Err(bad()) }),
            "i32" => {
                let n: i32 = v.parse().map_err(|_| bad())?;
                let (lo, hi) = if name.contains("WANTED") { (0,6) }
                    else if name.contains("TYRE_FIXED") { (0,7) }
                    else if name.contains("DOORS_LOCKED") { (0,20) }
                    else if name.contains("VEHICLE_LIGHTS") { (0,3) }
                    else { (-1000,1000) };
                if !(lo..=hi).contains(&n) { return Err(bad()); }
                NativeArg::Cell(n as i64 as u64)
            },
            "u32" => {
                let n = if let Some(w) = v.strip_prefix("joaat:") {
                    if !valid_weather_name(&w.to_ascii_uppercase()) { return Err(bad()); }
                    weather_hash(w)
                } else if let Some(h) = v.strip_prefix("0x") {
                    u32::from_str_radix(h,16).map_err(|_| bad())?
                } else { v.parse::<u32>().map_err(|_| bad())? };
                NativeArg::Cell(n.into())
            },
            "f32" => {
                let n: f32 = v.parse().map_err(|_| bad())?;
                let (lo, hi) = if name.contains("TIME_SCALE") { (0.01,1.0) }
                    else if name.contains("HEALTH") || name.contains("DIRT_LEVEL") || name.contains("NITROUS") || name.contains("PUDDLE") { (0.0,1.0) }
                    else if name.contains("HEADING") { (-6.284,6.284) }
                    else if name.contains("MOVE_RATE") { (0.0,5.0) }
                    else if name.contains("WEATHER_TYPE") { (0.0,600.0) }
                    else { (-100.0,100.0) };
                if !n.is_finite() || n < lo || n > hi { return Err(bad()); }
                NativeArg::Cell(n.to_bits().into())
            },
            _ => return Err(bad()),
        });
    }
    Ok(Command::Native { name: spec.name, args })
}

fn parse_trainer(name: &str, values: &[String]) -> Result<Command, String> {
    use TrainerAction::*;
    let count = |n| if values.len() == n { Ok(()) } else { Err(format!("{name}: expected {n} parameters")) };
    let float = |i: usize, lo: f32, hi: f32| -> Result<f32, String> {
        let v = values.get(i).and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite() && *v >= lo && *v <= hi)
            .ok_or_else(|| format!("{name}: parameter {} outside {lo}..={hi}", i+1))?;
        Ok(v)
    };
    let uint = |lo: u32, hi: u32| -> Result<u32,String> {
        count(1)?;
        values[0].trim().parse::<u32>().ok().filter(|v| *v >= lo && *v <= hi)
            .ok_or_else(|| format!("{name}: integer outside {lo}..={hi}"))
    };
    let hash = |i: usize, bits: u32| -> Result<u64,String> {
        let v = values.get(i).map(|x| x.trim()).ok_or("Model/item hash missing")?;
        let h = v.strip_prefix("0x").or_else(|| v.strip_prefix("0X"))
            .and_then(|h| u64::from_str_radix(h,16).ok()).filter(|h| *h != 0 && (bits==64 || *h<=u32::MAX as u64))
            .ok_or_else(|| format!("{name}: expected nonzero {bits}-bit hexadecimal hash"))?;
        Ok(h)
    };
    let qty = |i: usize| values.get(i).and_then(|v| v.trim().parse::<u32>().ok())
        .filter(|v| (1..=999).contains(v)).ok_or_else(|| format!("{name}: quantity must be 1–999"));
    let flag = |i: usize| match values.get(i).map(|v|v.trim()) {
        Some("true")=>Ok(true),Some("false")=>Ok(false),_=>Err(format!("{name}: invalid boolean"))
    };
    if let Some(option) = name.strip_prefix("VOID::TRAINER_OPTION_") {
        let &(key, kind) = FEATURES.iter().find(|feature| feature.0.eq_ignore_ascii_case(option))
            .ok_or_else(|| format!("Unknown trainer action {name}"))?;
        let value = match kind {
            FeatureKind::Once => { count(0)?; 0 },
            FeatureKind::Switch => {
                count(1)?;
                match values[0].trim() {
                    "toggle" => 0,
                    "on" => 1,
                    "off" => 2,
                    _ => return Err(format!("{name}: expected toggle, on or off")),
                }
            },
            FeatureKind::Pick(picks) => uint(0, u32::from(picks) - 1)? as u8,
        };
        return Ok(Command::Trainer(Feature { key, value }));
    }
    let action = match name {
        "VOID::TRAINER_GIVE_LOADOUT" => Loadout(uint(0, u32::from(LOADOUT_COUNT) - 1)? as u8),
        "VOID::TRAINER_WORLD_GRAVITY" => { count(1)?; WorldGravity(float(0,0.02,3.0)?) },
        "VOID::TRAINER_PLAYER_ALPHA" => PlayerAlpha(uint(0,255)? as u8),
        "VOID::TRAINER_VEHICLE_ALPHA" => VehicleAlpha(uint(0,255)? as u8),
        "VOID::TRAINER_VEHICLE_STOP" => { count(0)?; VehicleStop },
        "VOID::TRAINER_VEHICLE_GRAVITY" => { count(1)?; VehicleGravity(float(0,0.0,35.0)?) },
        "VOID::TRAINER_VEHICLE_REFUEL" => { count(0)?; VehicleRefuel },
        "VOID::TRAINER_SET_WAYPOINT" => { count(3)?; SetWaypoint([
            float(0,-20000.0,20000.0)?,float(1,-20000.0,20000.0)?,float(2,-2000.0,10000.0)?]) },
        "VOID::TRAINER_CLEAR_WAYPOINT" => { count(0)?; ClearWaypoint },
        "VOID::TRAINER_CLOCK_RATE" => ClockRate(uint(100,600000)?),
        "VOID::TRAINER_NOCLIP_TOGGLE" => { count(1)?; NoclipToggle(float(0,1.,30.)?) },
        "VOID::TRAINER_NOCLIP_OFF" => { count(0)?; NoclipOff },
        "VOID::TRAINER_TELEPORT_WAYPOINT" => { count(0)?; WaypointTeleport },
        "VOID::TRAINER_REMOVE_PLAYER_OUTERWEAR" => { count(0)?; RemovePlayerOuterwear },
        "VOID::TRAINER_REMOVE_PLAYER_ALL_CLOTHING" => { count(0)?; RemovePlayerAllClothing },
        "VOID::TRAINER_REMOVE_NEARBY_OUTERWEAR" => { count(1)?; RemoveNearbyOuterwear(float(0,2.,25.)?) },
        "VOID::TRAINER_REMOVE_NEARBY_ALL_CLOTHING" => { count(1)?; RemoveNearbyAllClothing(float(0,2.,25.)?) },
        "VOID::TRAINER_SPAWN_VEHICLE" => { count(1)?; SpawnVehicle(hash(0,64)?) },
        "VOID::TRAINER_SPAWN_NPC" => { count(2)?; SpawnNpc { model:hash(0,64)?,distance:float(1,2.,30.)? } },
        "VOID::TRAINER_SPAWN_PROP" => { count(3)?; SpawnProp { model:hash(0,64)?,distance:float(1,2.,30.)?,dynamic:flag(2)? } },
        "VOID::TRAINER_GIVE_ITEM" => { count(2)?; GiveItem {hash:hash(0,32)? as u32,quantity:qty(1)?} },
        "VOID::TRAINER_GIVE_WEAPON" => { count(3)?; GiveWeapon {hash:hash(0,32)? as u32,ammo:qty(1)?,equip:flag(2)?} },
        "VOID::TRAINER_GIVE_AMMO" => { count(2)?; GiveAmmo {hash:hash(0,32)? as u32,quantity:qty(1)?} },
        _ => return Err(format!("Unknown trainer action {name}")),
    };
    Ok(Command::Trainer(action))
}

fn command_from_preset(name: &str, values: &[String]) -> Result<Command, String> {
    if name.starts_with("VOID::TRAINER_") { return parse_trainer(name, values); }
    let int = |i: usize, lo: i64, hi: i64| -> Result<i64, String> {
        let v: i64 = values
            .get(i)
            .ok_or_else(|| format!("{name}: missing parameter {}", i + 1))?
            .trim()
            .parse()
            .map_err(|_| format!("{name}: parameter {} is not a number", i + 1))?;
        if v < lo || v > hi {
            return Err(format!(
                "{name}: parameter {} = {v} outside {lo}..={hi}",
                i + 1
            ));
        }
        Ok(v)
    };
    let boolean = |i: usize| -> Result<bool, String> {
        match values.get(i).map(|s| s.trim()) {
            Some("true") => Ok(true),
            Some("false") => Ok(false),
            _ => Err(format!("{name}: parameter {} is not true/false", i + 1)),
        }
    };
    let target_is = |i: usize, want: &str| -> Result<(), String> {
        if values.get(i).map(|s| s.trim()) == Some(want) {
            Ok(())
        } else {
            Err(format!("{name}: only target '{want}' is supported"))
        }
    };
    match name {
        "VOID::NOTIFY" => Ok(Command::Notify(clamp_chars(
            values.first().map(String::as_str).unwrap_or("VOID app"),
            96,
        ))),
        "VOID::HEAL" => Ok(Command::Heal),
        "VOID::REPAIR_VEHICLE" => Ok(Command::RepairVehicle),
        "VOID::CLEAN_VEHICLE" => Ok(Command::CleanVehicle),
        "VOID::CLEAR_WANTED" => Ok(Command::ClearWanted),
        "VOID::TELEPORT_WAYPOINT" => Ok(Command::TeleportWaypoint),
        "CLOCK::SET_CLOCK_TIME" => Ok(Command::SetTime {
            hour: int(0, 0, 23)? as u8,
            minute: int(1, 0, 59)? as u8,
            second: int(2, 0, 59)? as u8,
        }),
        "CLOCK::PAUSE_CLOCK" => Ok(Command::FreezeTime(boolean(0)?)),
        "MISC::SET_WEATHER_TYPE" if values.len() == 1 => {
            let raw = values
                .first()
                .ok_or("MISC::SET_WEATHER_TYPE: missing weather")?;
            let w = raw
                .trim()
                .strip_prefix("joaat:")
                .unwrap_or(raw.trim())
                .to_ascii_uppercase();
            if valid_weather_name(&w) {
                Ok(Command::SetWeather(w))
            } else {
                Err(format!("MISC::SET_WEATHER_TYPE: bad weather name '{raw}'"))
            }
        }
        "MISC::CLEAR_OVERRIDE_WEATHER" | "MISC::CLEAR_WEATHER_TYPE_PERSIST" => {
            Ok(Command::ClearWeather)
        }
        "ENTITY::SET_ENTITY_INVINCIBLE" if values.first().map(String::as_str) == Some("player") => {
            target_is(0, "player")?;
            Ok(Command::GodMode(boolean(1)?))
        }
        "VEHICLE::SET_VEHICLE_FIXED" => {
            target_is(0, "vehicle")?;
            Ok(Command::RepairVehicle)
        }
        "VEHICLE::_RESET_ALL_VEHICLE_DIRT" => {
            target_is(0, "vehicle")?;
            Ok(Command::CleanVehicle)
        }
        "PLAYER::CLEAR_PLAYER_WANTED_LEVEL" => {
            target_is(0, "player")?;
            Ok(Command::ClearWanted)
        }
        "PLAYER::SET_PLAYER_WANTED_LEVEL" => {
            target_is(0, "player")?;
            Ok(Command::SetWanted(int(1, 0, 6)? as u8))
        }
        _ => parse_native(name, values),
    }
}

fn command_from_object(obj: &Json) -> Result<Command, String> {
    let ty = obj
        .get("type")
        .and_then(Json::as_str)
        .ok_or("command.type missing")?;
    let num = |k: &str, lo: i64, hi: i64| -> Result<i64, String> {
        let v = obj
            .get(k)
            .and_then(Json::as_i64)
            .ok_or_else(|| format!("command.{k} missing"))?;
        if v < lo || v > hi {
            return Err(format!("command.{k} = {v} outside {lo}..={hi}"));
        }
        Ok(v)
    };
    match ty {
        "notify" => {
            let m = obj
                .get("message")
                .and_then(Json::as_str)
                .unwrap_or("VOID app");
            Ok(Command::Notify(clamp_chars(m, 96)))
        }
        "set_time" => Ok(Command::SetTime {
            hour: num("hour", 0, 23)? as u8,
            minute: num("minute", 0, 59)? as u8,
            second: obj
                .get("second")
                .and_then(Json::as_i64)
                .unwrap_or(0)
                .clamp(0, 59) as u8,
        }),
        "freeze_time" => Ok(Command::FreezeTime(
            obj.get("enabled").and_then(Json::as_bool).unwrap_or(true),
        )),
        "set_weather" => {
            let w = obj
                .get("weather")
                .and_then(Json::as_str)
                .ok_or("command.weather missing")?
                .to_ascii_uppercase();
            if valid_weather_name(&w) {
                Ok(Command::SetWeather(w))
            } else {
                Err(format!("bad weather name '{w}'"))
            }
        }
        "clear_weather" => Ok(Command::ClearWeather),
        "heal" => Ok(Command::Heal),
        "repair_vehicle" => Ok(Command::RepairVehicle),
        "clean_vehicle" => Ok(Command::CleanVehicle),
        "clear_wanted" => Ok(Command::ClearWanted),
        "set_wanted" => Ok(Command::SetWanted(num("level", 0, 6)? as u8)),
        "god_mode" => Ok(Command::GodMode(
            obj.get("enabled").and_then(Json::as_bool).unwrap_or(true),
        )),
        "teleport_waypoint" => Ok(Command::TeleportWaypoint),
        other => Err(format!("unknown command type '{other}'")),
    }
}

const MARKER: &str = "-- void-app-command: ";

fn percent_decode(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = s.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Extract a validated command from editor Luau text. Only the marker line is
/// read; the script body is never executed or trusted.
fn command_from_code(code: &str) -> Result<Command, String> {
    let rest = code
        .strip_prefix(MARKER)
        .ok_or("custom Luau has no VOID runtime")?;
    let line = rest.lines().next().ok_or("empty command marker")?;
    let decoded = percent_decode(line.trim()).ok_or("bad command marker encoding")?;
    let parsed = Json::parse(&decoded).map_err(|e| format!("bad command marker: {e}"))?;
    let arr = parsed.as_array().ok_or("command marker is not an array")?;
    let name = arr
        .first()
        .and_then(Json::as_str)
        .ok_or("command marker has no name")?;
    let values: Vec<String> = arr
        .get(3)
        .and_then(Json::as_array)
        .map(|vs| {
            vs.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    command_from_preset(name, &values)
}

fn parse_row(obj: &Json) -> Row {
    let label = clamp_chars(
        obj.get("label")
            .and_then(Json::as_str)
            .unwrap_or("Untitled"),
        MAX_LABEL_CHARS,
    );
    let kind = obj.get("kind").and_then(Json::as_str).unwrap_or("lua");
    let confirm = obj.get("confirm").and_then(Json::as_bool).unwrap_or(false);
    let base = Row {
        label: label.clone(),
        kind: RowKind::Unsupported,
        target: obj
            .get("target")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_string(),
        command: None,
        confirm,
        toggle: obj.get("toggle").and_then(Json::as_bool).unwrap_or(false),
        value: obj.get("value").and_then(Json::as_i64).unwrap_or(0) as i32,
        min: obj.get("min").and_then(Json::as_i64).unwrap_or(0) as i32,
        max: obj.get("max").and_then(Json::as_i64).unwrap_or(100) as i32,
        step: (obj.get("step").and_then(Json::as_i64).unwrap_or(1) as i32).max(1),
        unsupported_reason: None,
    };
    match kind {
        "folder" => Row {
            kind: RowKind::Folder,
            ..base
        },
        "back" => Row {
            kind: RowKind::Back,
            ..base
        },
        "teleport" => Row {
            kind: RowKind::Command,
            command: Some(Command::TeleportWaypoint),
            ..base
        },
        "toggle" => {
            let command = obj.get("command").map(command_from_object);
            match command {
                Some(Err(e)) => Row::unsupported(label, &e),
                other => Row {
                    kind: RowKind::Toggle,
                    command: other.and_then(Result::ok),
                    ..base
                },
            }
        }
        "numeric" => {
            let mut row = Row {
                kind: RowKind::Numeric,
                ..base
            };
            if row.max < row.min {
                std::mem::swap(&mut row.min, &mut row.max);
            }
            row.value = row.value.clamp(row.min, row.max);
            row
        }
        "command" => match obj.get("command").map(command_from_object) {
            Some(Ok(c)) => Row {
                kind: RowKind::Command,
                command: Some(c),
                ..base
            },
            Some(Err(e)) => Row::unsupported(label, &e),
            None => Row::unsupported(label, "command row has no command object"),
        },
        // "lua" and anything unknown: only a whitelisted marker may execute.
        _ => {
            let code = obj.get("code").and_then(Json::as_str).unwrap_or("");
            match command_from_code(code) {
                Ok(c) => Row {
                    kind: RowKind::Command,
                    command: Some(c),
                    ..base
                },
                Err(e) => Row::unsupported(label, &e),
            }
        }
    }
}

fn parse_pages(value: &Json, warnings: &mut Vec<String>, app_name: &str) -> Vec<Page> {
    let Some(items) = value.as_array() else {
        warnings.push(format!("{app_name}: menu is not a page array"));
        return Vec::new();
    };
    let mut pages = Vec::new();
    for item in items.iter().take(MAX_PAGES) {
        let id = item
            .get("id")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_string();
        if id.is_empty() || pages.iter().any(|p: &Page| p.id == id) {
            warnings.push(format!(
                "{app_name}: skipped page with empty/duplicate id '{id}'"
            ));
            continue;
        }
        let title = clamp_chars(
            item.get("title").and_then(Json::as_str).unwrap_or("Menu"),
            32,
        );
        let rows = item
            .get("rows")
            .and_then(Json::as_array)
            .map(|rs| rs.iter().take(MAX_ROWS_PER_PAGE).map(parse_row).collect())
            .unwrap_or_default();
        pages.push(Page { id, title, rows });
    }
    pages
}

pub fn parse_registry(text: &str) -> Result<Registry, String> {
    let root = Json::parse(text)?;
    let (generation, drafts) = match &root {
        Json::Array(items) => (0, items.clone()),
        Json::Object(_) => (
            root.get("generation")
                .and_then(Json::as_i64)
                .unwrap_or(0)
                .max(0) as u64,
            root.get("apps")
                .and_then(Json::as_array)
                .cloned()
                .unwrap_or_default(),
        ),
        _ => return Err("registry root is neither an array nor an object".into()),
    };
    let mut registry = Registry {
        generation,
        apps: Vec::new(),
        warnings: Vec::new(),
    };
    let mut taken: Vec<u32> = Vec::new();
    for (index, draft) in drafts.iter().take(MAX_APPS).enumerate() {
        let name = clamp_chars(
            draft
                .get("name")
                .and_then(Json::as_str)
                .unwrap_or("")
                .trim(),
            MAX_NAME_CHARS,
        );
        if name.is_empty() {
            registry
                .warnings
                .push(format!("app {}: skipped, empty name", index + 1));
            continue;
        }
        // Legacy drafts have no id; derive a stable one from name+index so a
        // later save can persist it. New drafts always carry `id`.
        let id = draft
            .get("id")
            .and_then(Json::as_str)
            .filter(|s| !s.is_empty() && s.len() <= 64)
            .map(str::to_string)
            .unwrap_or_else(|| {
                format!(
                    "legacy-{}-{index}",
                    name.to_ascii_lowercase().replace(' ', "-")
                )
            });
        if registry.apps.iter().any(|a| a.id == id) {
            registry
                .warnings
                .push(format!("{name}: skipped, duplicate id '{id}'"));
            continue;
        }
        let native_id = match draft.get("native_id").and_then(Json::as_i64) {
            Some(v) if v > 0 && v <= i64::from(u32::MAX) && !taken.contains(&(v as u32)) => {
                v as u32
            }
            _ => native_id_for(&id, &taken),
        };
        taken.push(native_id);
        let pages = match draft.get("menu") {
            Some(Json::Str(menu)) => match Json::parse(menu) {
                Ok(parsed) => parse_pages(&parsed, &mut registry.warnings, &name),
                Err(e) => {
                    registry
                        .warnings
                        .push(format!("{name}: menu JSON invalid: {e}"));
                    Vec::new()
                }
            },
            Some(other) => parse_pages(other, &mut registry.warnings, &name),
            None => match draft.get("pages") {
                Some(p) => parse_pages(p, &mut registry.warnings, &name),
                None => Vec::new(),
            },
        };
        let (exe, exe_error) = match draft.get("exe") {
            None | Some(Json::Null) => (None, None),
            Some(value) => match parse_exe(value) {
                Ok(exe) => (Some(exe), None),
                Err(e) => {
                    registry.warnings.push(format!("{name}: {e}"));
                    (None, Some(e))
                }
            },
        };
        // A program has no menu; one that cannot be opened says why.
        let pages = if exe.is_some() || exe_error.is_some() {
            let why = exe_error.as_deref().unwrap_or("runs a program");
            vec![Page {
                id: "home".into(),
                title: "PC program".into(),
                rows: vec![Row::unsupported(clamp_chars(why, 46), why)],
            }]
        } else if pages.is_empty() {
            vec![Page {
                id: "home".into(),
                title: "Main menu".into(),
                rows: vec![Row::unsupported(
                    "No menu rows".into(),
                    "add rows in App Maker",
                )],
            }]
        } else {
            pages
        };
        let icon_key = draft
            .get("icon_key")
            .and_then(Json::as_str)
            .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            .unwrap_or("")
            .to_ascii_lowercase();
        registry.apps.push(AppDef {
            id,
            native_id,
            name,
            icon_key,
            pages,
            exe,
        });
    }
    if drafts.len() > MAX_APPS {
        registry.warnings.push(format!(
            "registry has {} apps; only {MAX_APPS} are shown",
            drafts.len()
        ));
    }
    Ok(registry)
}

// ---------------------------------------------------------------------------
// Menu navigation
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    None,
    /// Leave the custom app and return to the phone home screen.
    CloseApp,
    Run(Command),
    Status(String),
}

#[derive(Clone, Debug)]
pub struct MenuState {
    pub app_id: String,
    /// Page stack; last is current. Never empty while an app is open.
    pub stack: Vec<String>,
    pub selected: usize,
    /// Row awaiting confirmation, if any.
    pub confirming: Option<usize>,
    pub status: Option<String>,
    /// Mutable row state (toggles/numerics) keyed by (page, row).
    overrides: Vec<(String, usize, bool, i32)>,
}

impl MenuState {
    pub fn open(app: &AppDef) -> Self {
        MenuState {
            app_id: app.id.clone(),
            stack: vec![app.home_page().id.clone()],
            selected: 0,
            confirming: None,
            status: None,
            overrides: Vec::new(),
        }
    }

    pub fn current_page<'a>(&self, app: &'a AppDef) -> &'a Page {
        self.stack
            .last()
            .and_then(|id| app.page(id))
            .unwrap_or_else(|| app.home_page())
    }

    fn row_view(&self, page: &Page, index: usize) -> Row {
        let mut row = page.rows[index].clone();
        if let Some((_, _, toggle, value)) = self
            .overrides
            .iter()
            .find(|(p, i, _, _)| p == &page.id && *i == index)
        {
            row.toggle = *toggle;
            row.value = *value;
        }
        row
    }

    pub fn rows_view(&self, app: &AppDef) -> Vec<Row> {
        let page = self.current_page(app);
        (0..page.rows.len())
            .map(|i| self.row_view(page, i))
            .collect()
    }

    fn store_override(&mut self, page_id: &str, index: usize, toggle: bool, value: i32) {
        if let Some(slot) = self
            .overrides
            .iter_mut()
            .find(|(p, i, _, _)| p == page_id && *i == index)
        {
            slot.2 = toggle;
            slot.3 = value;
        } else {
            self.overrides
                .push((page_id.to_string(), index, toggle, value));
        }
    }

    pub fn move_selection(&mut self, app: &AppDef, delta: i32) {
        let len = self.current_page(app).rows.len();
        if len == 0 || self.confirming.is_some() {
            return;
        }
        let cur = self.selected.min(len - 1) as i32;
        self.selected = (cur + delta).rem_euclid(len as i32) as usize;
        self.status = None;
    }

    /// Left/right: adjust a numeric row, flip a toggle row.
    pub fn adjust(&mut self, app: &AppDef, delta: i32) -> Effect {
        let page = self.current_page(app).clone();
        if page.rows.is_empty() || self.confirming.is_some() {
            return Effect::None;
        }
        let index = self.selected.min(page.rows.len() - 1);
        let mut row = self.row_view(&page, index);
        match row.kind {
            RowKind::Numeric => {
                row.value = (row.value + delta * row.step).clamp(row.min, row.max);
                self.store_override(&page.id, index, row.toggle, row.value);
                self.status = Some(format!("{} = {}", row.label, row.value));
                Effect::Status(self.status.clone().unwrap())
            }
            RowKind::Toggle if delta != 0 => self.activate(app),
            _ => Effect::None,
        }
    }

    pub fn back(&mut self) -> Effect {
        if self.confirming.take().is_some() {
            self.status = Some("Cancelled".into());
            return Effect::Status("Cancelled".into());
        }
        if self.stack.len() > 1 {
            self.stack.pop();
            self.selected = 0;
            self.status = None;
            Effect::None
        } else {
            Effect::CloseApp
        }
    }

    pub fn activate(&mut self, app: &AppDef) -> Effect {
        let page = self.current_page(app).clone();
        if page.rows.is_empty() {
            return Effect::None;
        }
        // Confirmation dialog: activate = yes, back = no (handled in back()).
        if let Some(index) = self.confirming.take() {
            let row = self.row_view(&page, index.min(page.rows.len() - 1));
            return self.execute(app, &page, index, row);
        }
        let index = self.selected.min(page.rows.len() - 1);
        let row = self.row_view(&page, index);
        if row.confirm && matches!(row.kind, RowKind::Command | RowKind::Toggle) {
            self.confirming = Some(index);
            self.status = Some(format!("{}?  A = yes   B = no", row.label));
            return Effect::Status(self.status.clone().unwrap());
        }
        self.execute(app, &page, index, row)
    }

    fn execute(&mut self, app: &AppDef, page: &Page, index: usize, mut row: Row) -> Effect {
        match row.kind {
            RowKind::Folder => {
                if app.page(&row.target).is_some() {
                    self.stack.push(row.target.clone());
                    self.selected = 0;
                    self.status = None;
                    Effect::None
                } else {
                    self.status = Some(format!("Folder '{}' is missing", row.label));
                    Effect::Status(self.status.clone().unwrap())
                }
            }
            RowKind::Back => self.back(),
            RowKind::Toggle => {
                row.toggle = !row.toggle;
                self.store_override(&page.id, index, row.toggle, row.value);
                self.status = Some(format!(
                    "{} {}",
                    row.label,
                    if row.toggle { "ON" } else { "OFF" }
                ));
                match row.command {
                    Some(c) => Effect::Run(c),
                    None => Effect::Status(self.status.clone().unwrap()),
                }
            }
            RowKind::Numeric => {
                self.status = Some(format!(
                    "{} = {}  (left/right to change)",
                    row.label, row.value
                ));
                Effect::Status(self.status.clone().unwrap())
            }
            RowKind::Command => match row.command {
                Some(c) => {
                    self.status = Some(format!("{}…", row.label));
                    Effect::Run(c)
                }
                None => Effect::Status("No command bound to this row".into()),
            },
            RowKind::Unsupported => {
                let reason = row
                    .unsupported_reason
                    .unwrap_or_else(|| "unsupported row".into());
                self.status = Some(reason.clone());
                Effect::Status(reason)
            }
        }
    }

    pub fn set_status(&mut self, status: String) {
        self.status = Some(status);
    }
}

// ---------------------------------------------------------------------------
// Minimal strict JSON (no new engine dependency; builds use --locked)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(pairs) => pairs.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_array(&self) -> Option<&Vec<Json>> {
        match self {
            Json::Array(a) => Some(a),
            _ => None,
        }
    }
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(b) => Some(*b),
            _ => None,
        }
    }
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Json::Num(n) if n.is_finite() => Some(*n as i64),
            Json::Str(s) => s.trim().parse().ok(),
            _ => None,
        }
    }

    pub fn parse(text: &str) -> Result<Json, String> {
        let mut p = Parser {
            bytes: text.as_bytes(),
            pos: 0,
            depth: 0,
        };
        p.ws();
        let value = p.value()?;
        p.ws();
        if p.pos != p.bytes.len() {
            return Err(format!("trailing data at byte {}", p.pos));
        }
        Ok(value)
    }
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
    depth: usize,
}

impl Parser<'_> {
    fn ws(&mut self) {
        while self.pos < self.bytes.len()
            && matches!(self.bytes[self.pos], b' ' | b'\t' | b'\n' | b'\r')
        {
            self.pos += 1;
        }
    }
    fn peek(&self) -> Result<u8, String> {
        self.bytes
            .get(self.pos)
            .copied()
            .ok_or_else(|| "unexpected end of JSON".to_string())
    }
    fn value(&mut self) -> Result<Json, String> {
        self.depth += 1;
        if self.depth > 64 {
            return Err("JSON nested too deeply".into());
        }
        let out = match self.peek()? {
            b'{' => self.object(),
            b'[' => self.array(),
            b'"' => Ok(Json::Str(self.string()?)),
            b't' => self.literal("true", Json::Bool(true)),
            b'f' => self.literal("false", Json::Bool(false)),
            b'n' => self.literal("null", Json::Null),
            b'-' | b'0'..=b'9' => self.number(),
            other => Err(format!("unexpected byte {other:#x} at {}", self.pos)),
        };
        self.depth -= 1;
        out
    }
    fn literal(&mut self, word: &str, value: Json) -> Result<Json, String> {
        if self.bytes[self.pos..].starts_with(word.as_bytes()) {
            self.pos += word.len();
            Ok(value)
        } else {
            Err(format!("bad literal at {}", self.pos))
        }
    }
    fn number(&mut self) -> Result<Json, String> {
        let start = self.pos;
        while self.pos < self.bytes.len()
            && matches!(
                self.bytes[self.pos],
                b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9'
            )
        {
            self.pos += 1;
        }
        std::str::from_utf8(&self.bytes[start..self.pos])
            .ok()
            .and_then(|s| s.parse::<f64>().ok())
            .map(Json::Num)
            .ok_or_else(|| format!("bad number at {start}"))
    }
    fn string(&mut self) -> Result<String, String> {
        if self.peek()? != b'"' {
            return Err(format!("expected string at {}", self.pos));
        }
        self.pos += 1;
        let mut out = String::new();
        loop {
            let b = self.peek()?;
            self.pos += 1;
            match b {
                b'"' => return Ok(out),
                b'\\' => {
                    let esc = self.peek()?;
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000C}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let cp = self.hex4()?;
                            if (0xD800..0xDC00).contains(&cp) {
                                // Surrogate pair.
                                if self.bytes[self.pos..].starts_with(b"\\u") {
                                    self.pos += 2;
                                    let lo = self.hex4()?;
                                    let c =
                                        0x10000 + ((cp - 0xD800) << 10) + lo.saturating_sub(0xDC00);
                                    out.push(char::from_u32(c).unwrap_or('\u{FFFD}'));
                                } else {
                                    out.push('\u{FFFD}');
                                }
                            } else {
                                out.push(char::from_u32(cp).unwrap_or('\u{FFFD}'));
                            }
                        }
                        _ => return Err(format!("bad escape at {}", self.pos)),
                    }
                }
                _ => {
                    // Copy the full UTF-8 sequence starting at b.
                    let start = self.pos - 1;
                    let len = if b < 0x80 {
                        1
                    } else if b >> 5 == 0b110 {
                        2
                    } else if b >> 4 == 0b1110 {
                        3
                    } else {
                        4
                    };
                    let end = (start + len).min(self.bytes.len());
                    match std::str::from_utf8(&self.bytes[start..end]) {
                        Ok(s) => {
                            out.push_str(s);
                            self.pos = end;
                        }
                        Err(_) => return Err(format!("invalid UTF-8 in string at {start}")),
                    }
                }
            }
        }
    }
    fn hex4(&mut self) -> Result<u32, String> {
        let s = self
            .bytes
            .get(self.pos..self.pos + 4)
            .ok_or("short \\u escape")?;
        let v = u32::from_str_radix(std::str::from_utf8(s).map_err(|_| "bad \\u escape")?, 16)
            .map_err(|_| "bad \\u escape")?;
        self.pos += 4;
        Ok(v)
    }
    fn array(&mut self) -> Result<Json, String> {
        self.pos += 1;
        let mut items = Vec::new();
        self.ws();
        if self.peek()? == b']' {
            self.pos += 1;
            return Ok(Json::Array(items));
        }
        loop {
            self.ws();
            items.push(self.value()?);
            self.ws();
            match self.peek()? {
                b',' => self.pos += 1,
                b']' => {
                    self.pos += 1;
                    return Ok(Json::Array(items));
                }
                other => return Err(format!("expected , or ] got {other:#x} at {}", self.pos)),
            }
        }
    }
    fn object(&mut self) -> Result<Json, String> {
        self.pos += 1;
        let mut pairs = Vec::new();
        self.ws();
        if self.peek()? == b'}' {
            self.pos += 1;
            return Ok(Json::Object(pairs));
        }
        loop {
            self.ws();
            let key = self.string()?;
            self.ws();
            if self.peek()? != b':' {
                return Err(format!("expected : at {}", self.pos));
            }
            self.pos += 1;
            self.ws();
            let value = self.value()?;
            pairs.push((key, value));
            self.ws();
            match self.peek()? {
                b',' => self.pos += 1,
                b'}' => {
                    self.pos += 1;
                    return Ok(Json::Object(pairs));
                }
                other => return Err(format!("expected , or }} got {other:#x} at {}", self.pos)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn trainer_presets_validate_before_queueing() {
        use super::*;
        let parse = |name: &str, values: &[&str]| command_from_preset(name,&values.iter().map(|v| v.to_string()).collect::<Vec<_>>());
        assert_eq!(parse("VOID::TRAINER_WORLD_GRAVITY",&["0.5"]),Ok(Command::Trainer(TrainerAction::WorldGravity(0.5))));
        assert!(parse("VOID::TRAINER_WORLD_GRAVITY",&["NaN"]).is_err());
        assert_eq!(parse("VOID::TRAINER_NOCLIP_TOGGLE",&["10"]),Ok(Command::Trainer(TrainerAction::NoclipToggle(10.))));
        assert!(parse("VOID::TRAINER_NOCLIP_TOGGLE",&["31"]).is_err());
        assert_eq!(parse("VOID::TRAINER_NOCLIP_OFF",&[]),Ok(Command::Trainer(TrainerAction::NoclipOff)));
        assert_eq!(parse("VOID::TRAINER_TELEPORT_WAYPOINT",&[]),Ok(Command::Trainer(TrainerAction::WaypointTeleport)));
        assert_eq!(parse("VOID::TELEPORT_WAYPOINT",&[]),Ok(Command::TeleportWaypoint));
        assert!(parse("VOID::TRAINER_REMOVE_NEARBY_OUTERWEAR",&["26"]).is_err());
        assert_eq!(parse("VOID::TRAINER_REMOVE_NEARBY_ALL_CLOTHING",&["6.096"]),Ok(Command::Trainer(TrainerAction::RemoveNearbyAllClothing(6.096))));
        for bad in ["NaN","1.99","25.01","inf"] { assert!(parse("VOID::TRAINER_REMOVE_NEARBY_ALL_CLOTHING",&[bad]).is_err()); }
        assert!(parse("VOID::TRAINER_REMOVE_NEARBY_ALL_CLOTHING",&[]).is_err());
        assert!(parse("VOID::TRAINER_REMOVE_NEARBY_ALL_CLOTHING",&["6","7"]).is_err());
        assert_eq!(parse("VOID::TRAINER_REMOVE_PLAYER_OUTERWEAR",&[]),Ok(Command::Trainer(TrainerAction::RemovePlayerOuterwear)));
        assert_eq!(parse("VOID::TRAINER_REMOVE_PLAYER_ALL_CLOTHING",&[]),Ok(Command::Trainer(TrainerAction::RemovePlayerAllClothing)));
        assert!(parse("VOID::TRAINER_REMOVE_PLAYER_ALL_CLOTHING",&["extra"]).is_err());
        assert!(parse("VOID::TRAINER_PLAYER_ALPHA",&["256"]).is_err());
        assert!(parse("VOID::TRAINER_SET_WAYPOINT",&["1","2"]).is_err());
        assert!(parse("VOID::TRAINER_VEHICLE_STOP",&["extra"]).is_err());
        assert!(parse("VOID::TRAINER_UNKNOWN",&[]).is_err());
        assert_eq!(parse("VOID::TRAINER_OPTION_INVINCIBLE",&["on"]),Ok(Command::Trainer(TrainerAction::Feature{key:"invincible",value:1})));
        assert!(parse("VOID::TRAINER_OPTION_INVINCIBLE",&["1"]).is_err());
        assert_eq!(parse("VOID::TRAINER_OPTION_FLIP",&[]),Ok(Command::Trainer(TrainerAction::Feature{key:"flip",value:0})));
        assert_eq!(parse("VOID::TRAINER_OPTION_WEATHER",&["12"]),Ok(Command::Trainer(TrainerAction::Feature{key:"weather",value:12})));
        assert!(parse("VOID::TRAINER_OPTION_WEATHER",&["13"]).is_err());
        assert!(parse("VOID::TRAINER_OPTION_NOTHING",&[]).is_err());
        assert_eq!(parse("VOID::TRAINER_GIVE_LOADOUT",&["3"]),Ok(Command::Trainer(TrainerAction::Loadout(3))));
        assert!(parse("VOID::TRAINER_GIVE_LOADOUT",&["4"]).is_err());
        assert!(parse("VOID::TRAINER_CLOCK_RATE",&["0"]).is_err());
        assert!(parse("VOID::TRAINER_SPAWN_VEHICLE",&["0x0"]).is_err());
        assert!(parse("VOID::TRAINER_SPAWN_NPC",&["0x123","31"]).is_err());
        assert!(parse("VOID::TRAINER_GIVE_ITEM",&["0x100000000","1"]).is_err());
        assert!(parse("VOID::TRAINER_GIVE_WEAPON",&["0x123","1000","true"]).is_err());
        assert_eq!(parse("VOID::TRAINER_GIVE_AMMO",&["0x123","50"]),Ok(Command::Trainer(TrainerAction::GiveAmmo{hash:0x123,quantity:50})));
        assert_eq!(parse("VOID::TRAINER_VEHICLE_REFUEL",&[]),Ok(Command::Trainer(TrainerAction::VehicleRefuel)));
    }

    use super::*;

    fn registry() -> Registry {
        parse_registry(
            r#"{"version":2,"generation":7,"apps":[
              {"id":"app-a","name":"Trainer","icon_key":"","menu":"[{\"id\":\"home\",\"title\":\"Main\",\"rows\":[{\"label\":\"Heal\",\"kind\":\"command\",\"command\":{\"type\":\"heal\"}},{\"label\":\"World\",\"kind\":\"folder\",\"target\":\"world\"},{\"label\":\"God\",\"kind\":\"toggle\",\"command\":{\"type\":\"god_mode\",\"enabled\":true}},{\"label\":\"Back\",\"kind\":\"back\"}]},{\"id\":\"world\",\"title\":\"World\",\"rows\":[{\"label\":\"Noon\",\"kind\":\"lua\",\"code\":\"-- void-app-command: %5B%22CLOCK%3A%3ASET_CLOCK_TIME%22%2C%22Set%20time%22%2C%22World%22%2C%5B%2212%22%2C%220%22%2C%220%22%2C%22false%22%5D%5D\\ncode\"},{\"label\":\"Evil\",\"kind\":\"lua\",\"code\":\"os.execute('x')\"}]}]"},
              {"id":"app-b","name":"Second","menu":"[]"}
            ]}"#,
        )
        .unwrap()
    }

    #[test]
    fn parses_v2_registry_with_stable_unique_native_ids() {
        let r = registry();
        assert_eq!(r.generation, 7);
        assert_eq!(r.apps.len(), 2);
        assert_ne!(r.apps[0].native_id, r.apps[1].native_id);
        assert_eq!(r.apps[0].native_id & 0xFFFF_0000, NATIVE_ID_PREFIX);
        // Same input, same ids (persistent across restarts).
        assert_eq!(registry().apps[0].native_id, r.apps[0].native_id);
        assert_eq!(r.apps[1].pages[0].rows[0].kind, RowKind::Unsupported);
    }

    #[test]
    fn legacy_array_registry_still_parses() {
        let r = parse_registry(r#"[{"name":"Old","icon":"","menu":"[]"}]"#).unwrap();
        assert_eq!(r.apps.len(), 1);
        assert_eq!(r.apps[0].id, "legacy-old-0");
    }

    #[test]
    fn marker_commands_are_whitelisted_and_range_checked() {
        let r = registry();
        let world = &r.apps[0].pages[1];
        assert_eq!(
            world.rows[0].command,
            Some(Command::SetTime {
                hour: 12,
                minute: 0,
                second: 0
            })
        );
        assert_eq!(world.rows[1].kind, RowKind::Unsupported);
        assert!(
            command_from_preset(
                "CLOCK::SET_CLOCK_TIME",
                &["99".into(), "0".into(), "0".into()]
            )
            .is_err()
        );
        assert!(
            command_from_preset(
                "ENTITY::SET_ENTITY_INVINCIBLE",
                &["vehicle".into(), "true".into()]
            )
            .is_ok()
        );
    }

    #[test]
    fn expanded_native_catalog_validates_arguments() {
        assert!(matches!(command_from_preset("VEHICLE::SET_VEHICLE_ENGINE_HEALTH",
            &["vehicle".into(), "1".into()]), Ok(Command::Native { .. })));
        assert!(command_from_preset("VEHICLE::SET_VEHICLE_ENGINE_HEALTH",
            &["player".into(), "1".into()]).is_err());
        assert!(command_from_preset("VEHICLE::SET_VEHICLE_ENGINE_HEALTH",
            &["vehicle".into(), "1000".into()]).is_err());
        assert!(command_from_preset("MISC::SET_TIME_SCALE", &["NaN".into()]).is_err());
        assert!(command_from_preset("MISC::SET_TIME_SCALE", &["0.5".into()]).is_ok());
        assert!(command_from_preset("PLAYER::PLAYER_PED_ID", &[]).is_err());
        assert!(command_from_preset("CLOCK::GET_CLOCK_HOURS", &[]).is_ok());
        assert!(command_from_preset("MISC::SET_WEATHER_TYPE",
            &["joaat:CLEAR".into(),"true".into(),"true".into(),"false".into(),"0".into(),"false".into(),"false".into()]).is_ok());
    }

    #[test]
    fn navigation_folder_toggle_back_close() {
        let r = registry();
        let app = &r.apps[0];
        let mut menu = MenuState::open(app);
        assert_eq!(menu.activate(app), Effect::Run(Command::Heal));
        menu.move_selection(app, 1);
        assert_eq!(menu.activate(app), Effect::None);
        assert_eq!(menu.current_page(app).id, "world");
        assert_eq!(menu.back(), Effect::None);
        assert_eq!(menu.current_page(app).id, "home");
        menu.move_selection(app, 2);
        assert_eq!(menu.activate(app), Effect::Run(Command::GodMode(true)));
        assert!(menu.rows_view(app)[2].toggle);
        assert_eq!(menu.back(), Effect::CloseApp);
    }

    #[test]
    fn confirm_and_numeric_rows() {
        let r = parse_registry(
            r#"[{"id":"x","name":"X","menu":"[{\"id\":\"home\",\"title\":\"M\",\"rows\":[{\"label\":\"Wipe\",\"kind\":\"command\",\"confirm\":true,\"command\":{\"type\":\"clear_wanted\"}},{\"label\":\"Level\",\"kind\":\"numeric\",\"value\":3,\"min\":0,\"max\":6,\"step\":1}]}]"}]"#,
        )
        .unwrap();
        let app = &r.apps[0];
        let mut menu = MenuState::open(app);
        assert!(matches!(menu.activate(app), Effect::Status(_)));
        assert_eq!(menu.activate(app), Effect::Run(Command::ClearWanted));
        menu.move_selection(app, 1);
        menu.adjust(app, 1);
        assert_eq!(menu.rows_view(app)[1].value, 4);
        for _ in 0..10 {
            menu.adjust(app, 1);
        }
        assert_eq!(menu.rows_view(app)[1].value, 6);
    }

    #[test]
    fn programs_are_checked_and_replace_the_menu() {
        let app = |exe: &str| {
            let text = format!(r#"[{{"id":"p","name":"Program","menu":"[]","exe":{exe}}}]"#);
            parse_registry(&text).unwrap().apps.remove(0)
        };
        let ok = app(r#"{"path":"C:\\Tools\\My App.exe","args":"--one \"two\"","zoom":400}"#);
        let exe = ok.exe.expect("a full path to an .exe is taken");
        assert_eq!(exe.path, r"C:\Tools\My App.exe");
        assert_eq!((exe.zoom, exe.close_on_leave, exe.sideways), (250, false, false));
        let wide = app(r#"{"path":"C:\\a.exe","sideways":true}"#);
        assert!(wide.exe.unwrap().sideways);
        assert_eq!(app("null").exe, None);
        for bad in [
            r#"{"path":""}"#,
            r#"{"path":"notepad.exe"}"#,
            r#"{"path":"\\\\server\\share\\a.exe"}"#,
            r#"{"path":"C:\\a\\..\\b.exe"}"#,
            r#"{"path":"C:\\a.bat"}"#,
            r#"{"path":"C:\\a.txt:b.exe"}"#,
            r#"{"path":"C:\\a\".exe"}"#,
            r#"{"path":"C:\\a.exe","args":"x\ny"}"#,
        ] {
            let app = app(bad);
            assert_eq!(app.exe, None, "{bad}");
            assert_eq!(app.pages[0].rows[0].kind, RowKind::Unsupported);
        }
    }

    #[test]
    fn json_parser_handles_escapes_and_rejects_garbage() {
        let v = Json::parse(r#"{"a":"x\né😀","b":[1,-2.5e2,true,null]}"#).unwrap();
        assert_eq!(v.get("a").and_then(Json::as_str), Some("x\né😀"));
        assert!(Json::parse("{oops}").is_err());
        assert!(Json::parse("[1,]").is_err());
        assert!(Json::parse("{} extra").is_err());
    }
}

// ---------------------------------------------------------------------------
// Shared runtime state: written by the tile hooks (`void_phone`), driven by
// GameInput, rendered by the overlay, drained by the command executor.
// ---------------------------------------------------------------------------

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Input action bits, matching `larp_hle::settings` menu actions.
pub mod action {
    pub const UP: u32 = 1 << 0;
    pub const DOWN: u32 = 1 << 1;
    pub const LEFT: u32 = 1 << 2;
    pub const RIGHT: u32 = 1 << 3;
    pub const CONFIRM: u32 = 1 << 4;
    pub const BACK: u32 = 1 << 5;
}

struct Shared {
    registry: Registry,
    menu: Option<MenuState>,
    /// Commands waiting for the title-thread executor in `void_phone`.
    queue: Vec<Command>,
    /// Bumped on every visible change so the renderer redraws once.
    revision: u64,
    held: u32,
    wait_release: bool,
}

static SHARED: Mutex<Option<Shared>> = Mutex::new(None);
static MENU_OPEN: AtomicBool = AtomicBool::new(false);
static COMMANDS_PENDING: AtomicBool = AtomicBool::new(false);
static HOMESCREEN_SEEN: AtomicU64 = AtomicU64::new(0);

fn shared() -> std::sync::MutexGuard<'static, Option<Shared>> {
    SHARED.lock().unwrap_or_else(|e| e.into_inner())
}

fn ensure(state: &mut Option<Shared>) -> &mut Shared {
    state.get_or_insert_with(|| Shared {
        registry: Registry::default(),
        menu: None,
        queue: Vec::new(),
        revision: 0,
        held: 0,
        wait_release: false,
    })
}

/// Replace the registry (live push). An open menu whose app vanished or
/// changed shape is closed rather than left pointing at stale rows.
pub fn set_registry(registry: Registry) {
    let mut guard = shared();
    let state = ensure(&mut guard);
    if let Some(menu) = &state.menu {
        let still_valid = registry
            .apps
            .iter()
            .find(|a| a.id == menu.app_id)
            .is_some_and(|a| menu.stack.iter().all(|p| a.page(p).is_some()));
        if !still_valid {
            state.menu = None;
            MENU_OPEN.store(false, Ordering::Release);
        }
    }
    state.registry = registry;
    state.revision += 1;
}

pub fn registry_snapshot() -> Registry {
    let mut guard = shared();
    ensure(&mut guard).registry.clone()
}

pub fn app_count() -> usize {
    let mut guard = shared();
    ensure(&mut guard).registry.apps.len()
}

/// Open the app with this native id. Returns its name when opened.
pub fn open_app(native_id: u32) -> Option<String> {
    let mut guard = shared();
    let state = ensure(&mut guard);
    let app = state.registry.app_by_native(native_id)?.clone();
    state.menu = Some(MenuState::open(&app));
    state.held = 0;
    state.wait_release = true;
    state.revision += 1;
    MENU_OPEN.store(true, Ordering::Release);
    Some(app.name)
}

/// The open app's id, name and program, when it is one of this PC's.
pub fn open_exe() -> Option<(String, String, ExeApp)> {
    if !menu_open() {
        return None;
    }
    let mut guard = shared();
    let state = ensure(&mut guard);
    let menu = state.menu.as_ref()?;
    let app = state.registry.apps.iter().find(|a| a.id == menu.app_id)?;
    Some((app.id.clone(), app.name.clone(), app.exe.clone()?))
}

pub fn close_app() {
    let mut guard = shared();
    let state = ensure(&mut guard);
    state.menu = None;
    state.revision += 1;
    MENU_OPEN.store(false, Ordering::Release);
}

pub fn menu_open() -> bool {
    MENU_OPEN.load(Ordering::Acquire)
}

/// Note that the phone home screen refreshed (RT probe + lifecycle logs).
pub fn note_homescreen() {
    // The native home list can refresh behind an open custom app. Do not
    // invalidate its learned render target while that app owns the phone.
    if !menu_open() { HOMESCREEN_SEEN.fetch_add(1, Ordering::Relaxed); }
}

pub fn homescreen_seen() -> u64 {
    HOMESCREEN_SEEN.load(Ordering::Relaxed)
}

/// Feed held input actions; edge-triggered inside. Returns true while the
/// custom app owns input (title input must be blocked).
pub fn input(held: u32) -> bool {
    if !menu_open() {
        return false;
    }
    let mut guard = shared();
    let state = ensure(&mut guard);
    if state.wait_release && held & action::BACK == 0 {
        state.held = held;
        if held & action::CONFIRM == 0 { state.wait_release = false; }
        return true;
    }
    state.wait_release = false;
    let pressed = held & !state.held;
    state.held = held;
    let Some(menu) = state.menu.take() else {
        MENU_OPEN.store(false, Ordering::Release);
        return false;
    };
    let Some(app) = state
        .registry
        .apps
        .iter()
        .find(|a| a.id == menu.app_id)
        .cloned()
    else {
        MENU_OPEN.store(false, Ordering::Release);
        state.revision += 1;
        return false;
    };
    let mut menu = menu;
    let mut effect = Effect::None;
    if pressed & action::BACK != 0 {
        effect = menu.back();
    } else if pressed & action::UP != 0 {
        menu.move_selection(&app, -1);
    } else if pressed & action::DOWN != 0 {
        menu.move_selection(&app, 1);
    } else if pressed & action::LEFT != 0 {
        effect = menu.adjust(&app, -1);
    } else if pressed & action::RIGHT != 0 {
        effect = menu.adjust(&app, 1);
    } else if pressed & action::CONFIRM != 0 {
        effect = menu.activate(&app);
    }
    match effect {
        Effect::CloseApp => {
            state.menu = None;
            MENU_OPEN.store(false, Ordering::Release);
        }
        Effect::Run(command) => {
            if state.queue.len() < 64 {
                state.queue.push(command);
                COMMANDS_PENDING.store(true, Ordering::Release);
            } else { menu.set_status("Command queue full; try again".into()); }
            state.menu = Some(menu);
        }
        _ => state.menu = Some(menu),
    }
    if pressed != 0 {
        state.revision += 1;
    }
    MENU_OPEN.load(Ordering::Acquire)
}

/// Take queued commands for execution on a title thread.
pub fn commands_pending() -> bool {
    COMMANDS_PENDING.load(Ordering::Acquire)
}

fn drain_matching(trainer: bool) -> Vec<Command> {
    let mut guard = shared();
    let queue = &mut ensure(&mut guard).queue;
    let mut commands = Vec::new();
    queue.retain(|c| {
        if matches!(c, Command::Trainer(_) | Command::TeleportWaypoint) == trainer { commands.push(c.clone()); false }
        else { true }
    });
    COMMANDS_PENDING.store(!queue.is_empty(), Ordering::Release);
    commands
}
pub fn drain_commands() -> Vec<Command> { drain_matching(false) }
/// Only the title update thread may consume trainer actions.
pub fn drain_trainer_commands() -> Vec<Command> { drain_matching(true) }

/// Report a command result back into the open menu's status line.
pub fn set_status(status: String) {
    let mut guard = shared();
    let state = ensure(&mut guard);
    if let Some(menu) = &mut state.menu {
        menu.set_status(status);
        state.revision += 1;
    }
}

pub fn revision() -> u64 {
    let mut guard = shared();
    ensure(&mut guard).revision
}

/// What the renderer needs for one frame of the open app.
#[derive(Clone, Debug)]
pub struct MenuSnapshot {
    pub app_name: String,
    pub icon_key: String,
    pub page_title: String,
    pub rows: Vec<String>,
    pub selected: usize,
    pub confirming: bool,
    pub status: Option<String>,
    pub revision: u64,
}

pub fn menu_snapshot() -> Option<MenuSnapshot> {
    let mut guard = shared();
    let state = ensure(&mut guard);
    let menu = state.menu.as_ref()?;
    let app = state.registry.apps.iter().find(|a| a.id == menu.app_id)?;
    let page = menu.current_page(app);
    Some(MenuSnapshot {
        app_name: app.name.clone(),
        icon_key: app.icon_key.clone(),
        page_title: page.title.clone(),
        rows: menu.rows_view(app).iter().map(Row::display_label).collect(),
        selected: menu.selected.min(page.rows.len().saturating_sub(1)),
        confirming: menu.confirming.is_some(),
        status: menu.status.clone(),
        revision: state.revision,
    })
}

#[cfg(test)]
mod queue_regression {
    use super::*;

    #[test]
    fn confirm_on_open_is_ignored_then_next_press_is_dispatched_once() {
        let registry = parse_registry(r#"[{"id":"queue-test","name":"Queue Test","menu":"[{\"id\":\"home\",\"title\":\"Main\",\"rows\":[{\"label\":\"Notify\",\"kind\":\"command\",\"command\":{\"type\":\"notify\",\"message\":\"Hello\"}}]}]"}]"#).unwrap();
        let id = registry.apps[0].native_id;
        set_registry(registry);
        assert_eq!(open_app(id).as_deref(), Some("Queue Test"));
        input(action::CONFIRM);
        assert!(!commands_pending());
        input(0);
        input(action::CONFIRM);
        input(action::CONFIRM);
        assert!(commands_pending());
        assert_eq!(drain_commands(), vec![Command::Notify("Hello".into())]);
        assert!(!commands_pending());
        assert!(!input(action::BACK));
        assert!(!menu_open());
        assert_eq!(open_app(id).as_deref(), Some("Queue Test"));
        assert!(!input(action::CONFIRM | action::BACK));
        assert!(!menu_open());
        close_app();
    }
}
