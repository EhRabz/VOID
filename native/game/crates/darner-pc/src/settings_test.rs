//! The settings test (F10, Performance): what each graphics setting costs on this PC, and a picture of each of its values.
//!
//! The player stands still somewhere and starts it. Time stands still from then on, the game gets no input, and one setting after the other gets its
//! other values ([`SUBJECTS`]): each time the card's work for a frame is measured ([`crate::render::watch_card`]) and a picture is taken. Before each
//! setting everything is as the player has it, and that is measured too, so that a card that slows down as it gets warm is not taken for a setting's.
//!
//! None of it goes to the player's file ([`settings::try_out`]): a game that ends in the middle of it begins again as it was. What came of it is in a
//! folder of its own beside the screenshots: `results.html` to look at, `results.csv` for a program, both written anew after every setting.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering::*};
use std::sync::{Once, OnceLock};
use std::time::{Duration, Instant};

use crate::render::{self, pictures};
use crate::scripthook::{self, Native};
use crate::{panels, screenshot, settings};

/// What is tried: the setting, and its values. (The one it has already is left out.) First what is most likely to matter, then those for which the
/// engine makes its pictures anew, then the rest: whoever stops it early has the best of it.
///
/// Not in it: the upscaler and what belongs to it, the resolution and ray tracing itself, which are the player's own choice; textures, which are a matter
/// of memory and take long to load; what counts from the next start only; and what nothing in the game reads.
const SUBJECTS: &[(&str, &[&str])] = &[
    ("draw_distance", &["60%", "80%", "100%", "125%"]),
    ("tree_detail_distance", &["1", "1.25", "2"]),
    ("imposter_quality", QUALITY),
    ("tree_quality", QUALITY),
    ("tree_tessellation_enabled", SWITCH),
    ("object_detail_distance", &["0.5", "0.75", "1", "1.5"]),
    ("grass_lod", &["0.5", "0.75", "1", "1.5"]),
    ("small_cull_threshold", &["0", "1", "2"]),
    ("tessellation", QUALITY),
    ("lighting_quality", QUALITY),
    ("rt_directional_shadows", QUALITY),
    ("distant_rt_shadows", SWITCH),
    ("directional_screen_space_shadow_quality", &["0", "1", "2", "3"]),
    ("shadow_grass_shadows", QUALITY),
    ("vrs_enabled", SWITCH),
    // The engine makes its pictures anew for these.
    ("global_illumination_quality", &["low", "medium", "high"]),
    ("directional_shadow_quality", QUALITY),
    ("local_shadow_quality", QUALITY),
    ("shadow_soft_shadows", QUALITY),
    ("volumetrics_lighting_quality", QUALITY),
    ("volumetrics_raymarch_resolution_unclamped", SWITCH),
    ("mirror_quality", QUALITY),
    ("subsurface_scatter_quality", QUALITY),
    ("deepsurface_quality", QUALITY),
    ("water_lighting_quality", QUALITY),
    ("water_simulation_quality", QUALITY),
    ("volumetrics_quality", QUALITY),
    ("rt_local_shadows", QUALITY),
    ("rt_dynamic_shadows", SWITCH),
    ("timecycle_quality", QUALITY),
    ("shadow_alpha_shadow_quality", QUALITY),
    ("water_quality", QUALITY),
    ("water_surface_wave_sim_quality", QUALITY),
    ("water_tessellation_quality", QUALITY),
    // The rest.
    ("bvh_quality", QUALITY),
    ("decal_quality", QUALITY),
    ("particle_quality", QUALITY),
    ("fur_display_quality", QUALITY),
    ("hair_simulation_quality", QUALITY),
    ("alpha_transmission", QUALITY),
    ("shadow_alpha_tinted_shadows", SWITCH),
    ("shadow_particle_shadows", SWITCH),
    ("world_height_shadow_quality", &["0", "1", "2", "3"]),
    ("vehicle_hd_count", &["0", "2", "4", "8"]),
    ("vehicle_lod_bias", &["-0.5", "0", "0.5"]),
    ("water_light", SWITCH),
    ("depth_of_field", SWITCH),
    ("heat_haze", SWITCH),
    ("lens_flare", SWITCH),
    ("lens_flares_screen_res_div_exponent", &["0", "1", "2"]),
    // Last: the engine left its reflections broken after it ([`crate::engine`], `reflection_tiles`), and so all pictures taken later.
    ("global_illumination_quality", &["ultra"]),
];
const QUALITY: &[&str] = &["low", "medium", "high", "ultra"];
const SWITCH: &[&str] = &["off", "on"];
/// What is held so while it runs: only the game's own frames are measured, and as many as the card can make.
const HELD: [(&str, &str); 4] = [("frame_generation", "off"), ("neural_rendering", "off"), ("frame_warp", "off"), ("frame_rate", "unlimited")];

/// Before the first measure; and after a change, before and after the wait for its programs.
const BEGINS: Duration = Duration::from_secs(10);
const SETTLES: Duration = Duration::from_millis(1500);
const MEASURES: Duration = Duration::from_millis(3500);
/// Programs that a change needs are waited for so long.
const PROGRAMS: Duration = Duration::from_secs(20);
const PICTURE: Duration = Duration::from_secs(10);
const LOOKS: Duration = Duration::from_millis(50);
/// Without an update of the game's scripts for so long it is paused.
const PAUSED: u64 = 4000;
/// How often a value is begun again after a pause.
const TRIES: u32 = 3;

// ---- The world stands still ---------------------------------------------------------------------------------------------------------------

const TIME_SCALE: Native = Native { rva: 0x3e9_1720, hash: 0xaf7a_b7a9_697d_509f };
const WIND_SPEED: Native = Native { rva: 0x3e9_21a0, hash: 0x23fb_5660_2ff3_d27d };
const SAVES: Native = Native { rva: 0x446_00c0, hash: 0xf5b0_5e48_c919_637e };
const IDLE_CAMERA: Native = Native { rva: 0x3cd_3dc0, hash: 0x7a1b_32df_74b5_2d9a };
const END_IDLE_CAMERA: Native = Native { rva: 0x3cd_9730, hash: 0x2c3f_3e76_6539_a5c9 };
const NATIVES: [Native; 5] = [TIME_SCALE, WIND_SPEED, SAVES, IDLE_CAMERA, END_IDLE_CAMERA];

/// Time as the test wants it.
const FREE: u8 = 0;
const ASKED: u8 = 1;
const STILL: u8 = 2;
const LET_GO: u8 = 3;
static TIME: AtomicU8 = AtomicU8::new(FREE);
/// When the game's scripts were last updated, by [`clock`].
static TURN: AtomicU64 = AtomicU64::new(0);

static RUNS: AtomicBool = AtomicBool::new(false);
static STOPS: AtomicBool = AtomicBool::new(false);
/// A picture is being taken: nothing of ours lies over it.
static BARE: AtomicBool = AtomicBool::new(false);

fn clock() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// After each update of the game's scripts, on their thread.
fn turn() {
    let now = clock();
    let before = TURN.swap(now, Relaxed);
    let number = |v: f32| u64::from(v.to_bits());
    // SAFETY: on the script thread, after its update; the functions were checked in `start`, with these arguments of theirs.
    unsafe {
        match TIME.load(Acquire) {
            // (A save that time stands still in does not come to its end.)
            ASKED if scripthook::call(SAVES, &[])[0] & 0xff == 0 => {
                scripthook::call(WIND_SPEED, &[number(0.0)]);
                scripthook::call(TIME_SCALE, &[number(0.0)]);
                let _ = TIME.compare_exchange(ASKED, STILL, AcqRel, Relaxed);
            }
            STILL => {
                // (The game's scripts set it too.)
                scripthook::call(TIME_SCALE, &[number(0.0)]);
                // (It comes when nobody touches anything.)
                if now / 100 != before / 100 && scripthook::call(IDLE_CAMERA, &[])[0] & 0xff != 0 {
                    scripthook::call(END_IDLE_CAMERA, &[]);
                }
            }
            LET_GO => {
                scripthook::call(TIME_SCALE, &[number(1.0)]);
                // (A negative one is the game's own.)
                scripthook::call(WIND_SPEED, &[number(-1.0)]);
                let _ = TIME.compare_exchange(LET_GO, FREE, AcqRel, Relaxed);
            }
            _ => {}
        }
    }
}

fn paused() -> bool {
    clock().saturating_sub(TURN.load(Relaxed)) > PAUSED
}

/// Whether it runs.
pub(crate) fn runs() -> bool {
    RUNS.load(Acquire)
}

/// The game gets no input: whoever turns the camera in the middle of it measures another picture.
pub(crate) fn holds() -> bool {
    runs() && !STOPS.load(Relaxed)
}

/// No panel lies over the picture now.
pub(crate) fn bare() -> bool {
    BARE.load(Relaxed)
}

// ---- Start and end ------------------------------------------------------------------------------------------------------------------------

/// Starts it. An error: why it cannot run now.
pub(crate) fn start() -> Result<(), String> {
    if !render::frames::world_drawn() {
        return Err("Load into the game first, then start the test.".into());
    }
    if !scripthook::check(&NATIVES) {
        return Err("The settings test can't hold this version of the game still.".into());
    }
    if RUNS.swap(true, AcqRel) {
        return Err("The settings test is running.".into());
    }
    static TURNS: Once = Once::new();
    TURNS.call_once(|| scripthook::each_update(turn));
    STOPS.store(false, Relaxed);
    TURN.store(clock(), Relaxed);
    let work = || {
        let ended = {
            let _over = Over;
            Held::take().run()
        };
        match ended {
            Ok(text) => panels::notice("Settings test", text),
            Err(why) => {
                tracing::warn!("settings test: {why}");
                panels::notice("Settings test", why);
            }
        }
    };
    std::thread::Builder::new().name("pc-settings-test".into()).spawn(work).map(drop).map_err(|e| {
        RUNS.store(false, Release);
        format!("The settings test did not start: {e}")
    })
}

/// It ends at the next occasion, with what it has.
pub(crate) fn stop() {
    STOPS.store(true, Relaxed);
}

/// When this goes the player has the controls again, also if the test fails in the middle.
struct Over;

impl Drop for Over {
    fn drop(&mut self) {
        BARE.store(false, Relaxed);
        STOPS.store(false, Relaxed);
        RUNS.store(false, Release);
    }
}

/// What the player has chosen for everything that is changed: it is so again when this goes, whatever happened.
struct Held(Vec<(&'static str, Option<usize>)>);

impl Held {
    fn take() -> Held {
        let keys = HELD.iter().map(|(key, _)| *key).chain(SUBJECTS.iter().map(|(key, _)| *key));
        // (What a variable of the environment says cannot be changed here.)
        Held(keys.filter_map(|key| settings::shown_one(key).filter(|o| o.fixed.is_none()).map(|o| (key, o.pick))).collect())
    }

    fn pick(&self, key: &str) -> Option<Option<usize>> {
        self.0.iter().find(|(of, _)| *of == key).map(|(_, pick)| *pick)
    }

    fn back(&self, key: &'static str) {
        if let Some(Err(why)) = self.pick(key).map(|pick| settings::try_pick(key, pick)) {
            tracing::warn!("settings test: {key} is not as it was: {why}");
        }
    }

    fn run(self) -> Result<String, String> {
        let folder = screenshot::home().ok_or("there is no folder for the results")?.join("settings-test").join(screenshot::time());
        std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        let subjects = subjects(|key| self.pick(key).is_some(), settings::counts);
        let mut test = Test { held: &self, folder, subjects, bases: Vec::new(), rows: Vec::new() };
        let ended = test.all();
        test.write()?;
        let (rows, folder) = (test.rows.len(), test.folder.display().to_string());
        tracing::info!("settings test: {rows} values in {folder}");
        match ended {
            Ok(()) => Ok(format!("Done, your settings are back. Results: {folder}")),
            Err(Broken::Stopped) => Ok(format!("Stopped after {rows} values, your settings are back. Results: {folder}")),
            Err(Broken::Paused) => Err(format!("The game was paused too often. {rows} values are in {folder}")),
        }
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        for (key, _) in &self.0 {
            self.back(key);
        }
        TIME.store(LET_GO, Release);
    }
}

// ---- The test -----------------------------------------------------------------------------------------------------------------------------

#[derive(Debug, PartialEq)]
enum Broken {
    Stopped,
    Paused,
}

/// A setting that is tried: what it has now, and what else it gets.
struct Subject {
    key: &'static str,
    has: String,
    values: Vec<&'static str>,
}

/// Those that can be changed (`can`), without the value each has (`counts`).
fn subjects(can: impl Fn(&str) -> bool, counts: impl Fn(&str) -> Option<String>) -> Vec<Subject> {
    let of = |&(key, values): &(&'static str, &'static [&'static str])| {
        let has = counts(key).unwrap_or_else(|| "?".into());
        let values: Vec<_> = values.iter().copied().filter(|v| *v != has).collect();
        Subject { key, has, values }
    };
    SUBJECTS.iter().filter(|(key, _)| can(key)).map(of).collect()
}

/// What one value was like.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Measure {
    /// The card's work for a frame in milliseconds, and how far the two halves of the measure are apart.
    card: f64,
    apart: f64,
    /// The engine's own frames in a second.
    fps: f64,
    /// MiB of the card's memory.
    memory: u64,
}

struct Row {
    /// Its place among the subjects, and the measures of what the player has before (at this place) and after it (at the next).
    subject: usize,
    value: &'static str,
    /// None: it could not be measured.
    is: Option<Measure>,
    picture: Option<String>,
}

struct Test<'a> {
    held: &'a Held,
    folder: PathBuf,
    subjects: Vec<Subject>,
    /// With the player's settings, before each subject and after the last: with the picture of it.
    bases: Vec<(Option<Measure>, Option<String>)>,
    rows: Vec<Row>,
}

/// Goes on in a while. An error: it is not to go on.
fn wait(long: Duration) -> Result<(), Broken> {
    let until = Instant::now() + long;
    loop {
        if STOPS.load(Relaxed) {
            return Err(Broken::Stopped);
        }
        if paused() {
            return Err(Broken::Paused);
        }
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(());
        }
        std::thread::sleep(left.min(LOOKS));
    }
}

/// Until the engine has heard of the change, the programs for it are there, and it is seen.
fn settles() -> Result<(), Broken> {
    let until = Instant::now() + PROGRAMS;
    while settings::waits() && Instant::now() < until {
        wait(LOOKS)?;
    }
    wait(SETTLES)?;
    let mut still = Instant::now();
    while still.elapsed() < Duration::from_millis(500) && Instant::now() < until {
        if render::pipelines_waiting() > 0 {
            still = Instant::now();
        }
        wait(LOOKS)?;
    }
    wait(SETTLES)
}

fn measured() -> Result<Option<Measure>, Broken> {
    render::watch_card();
    let until = Instant::now() + MEASURES;
    while Instant::now() < until {
        wait(LOOKS)?;
        render::card_is_watched();
    }
    let Some((card, apart)) = render::card_watched() else { return Ok(None) };
    let times = render::frames::last_minute();
    let mut long = 0.0;
    let count = times.iter().rev().take_while(|&&t| (long += f64::from(t), long <= MEASURES.as_secs_f64() * 1000.0).1).count();
    let all: f64 = times[times.len() - count..].iter().copied().map(f64::from).sum();
    let memory = render::figures::memory().map_or(0, |[[used, _], _]| used >> 20);
    Ok((all > 0.0).then(|| Measure { card, apart, fps: 1000.0 * count as f64 / all, memory }))
}

impl Test<'_> {
    fn all(&mut self) -> Result<(), Broken> {
        let values: usize = self.subjects.iter().map(|s| s.values.len()).sum();
        let (each, settled) = (2 * SETTLES + MEASURES + Duration::from_millis(1500), BEGINS.as_secs());
        let minutes = ((values + self.subjects.len()) as u64 * each.as_secs() + settled).div_ceil(60);
        panels::notice("Settings test", format!("{values} values, about {minutes} minutes. Hands off. F10 to stop."));
        tracing::info!("settings test: {} settings, {values} values, into {}", self.subjects.len(), self.folder.display());
        for (key, value) in HELD {
            if self.held.pick(key).is_some()
                && let Err(why) = settings::try_out(key, value)
            {
                tracing::warn!("settings test: {key} = {value}: {why}");
            }
        }
        // (The menu closes, and the notice is read.)
        wait(Duration::from_secs(3))?;
        TIME.store(ASKED, Release);
        while TIME.load(Acquire) == ASKED {
            wait(LOOKS)?;
        }
        wait(BEGINS)?;
        for at in 0..self.subjects.len() {
            let base = self.again(&format!("{:02}_before", at + 1), |_| Ok(()))?;
            self.bases.push(base);
            let (key, values) = (self.subjects[at].key, self.subjects[at].values.clone());
            for value in values {
                panels::brief(&format!("Settings test {}/{values_all}: {} = {value}", self.rows.len() + 1, label(key), values_all = self.rows_all()));
                let name = format!("{:02}_{key}_{}", at + 1, value.replace(['%', '/', ' '], ""));
                let done = self.again(&name, |_| settings::try_out(key, value));
                // (Also if it is stopped here: the next one is measured with this one as it was.)
                self.held.back(key);
                let (is, picture) = done?;
                match is {
                    Some(m) => tracing::info!("settings test: {key} = {value}: the card works {:.2} ms for a frame (halves {:.2} apart), {:.1} real fps, {} MiB", m.card, m.apart, m.fps, m.memory),
                    None => tracing::info!("settings test: {key} = {value}: not measured"),
                }
                self.rows.push(Row { subject: at, value, is, picture });
            }
            if let Err(why) = self.write() {
                tracing::warn!("settings test: {why}");
            }
        }
        let last = self.again("99_after", |_| Ok(()))?;
        self.bases.push(last);
        Ok(())
    }

    fn rows_all(&self) -> usize {
        self.subjects.iter().map(|s| s.values.len()).sum()
    }

    /// Changes something, measures it and takes its picture; after a pause of the game once more.
    fn again(&self, name: &str, change: impl Fn(&Self) -> Result<(), String>) -> Result<(Option<Measure>, Option<String>), Broken> {
        for _ in 0..TRIES {
            if let Err(why) = change(self) {
                tracing::warn!("settings test: {name}: {why}");
                return Ok((None, None));
            }
            match self.once(name) {
                Err(Broken::Paused) => {
                    tracing::info!("settings test: {name}: the game is paused");
                    while paused() {
                        if STOPS.load(Relaxed) {
                            return Err(Broken::Stopped);
                        }
                        std::thread::sleep(LOOKS);
                    }
                }
                done => return done,
            }
        }
        Err(Broken::Paused)
    }

    fn once(&self, name: &str) -> Result<(Option<Measure>, Option<String>), Broken> {
        settles()?;
        let is = measured()?;
        let file = format!("{name}.png");
        BARE.store(true, Relaxed);
        let taken = taken(&self.folder.join(&file));
        BARE.store(false, Relaxed);
        Ok((is, taken?.then_some(file)))
    }

    /// The measure a row is held against: between the one before and the one after it.
    fn base(&self, subject: usize) -> Option<Measure> {
        let [before, after] = [subject, subject + 1].map(|at| self.bases.get(at).and_then(|(m, _)| *m));
        match (before, after) {
            (Some(a), Some(b)) => Some(Measure { card: (a.card + b.card) / 2.0, apart: (a.card - b.card).abs(), fps: (a.fps + b.fps) / 2.0, memory: a.memory.midpoint(b.memory) }),
            (one, other) => one.or(other),
        }
    }

    fn write(&self) -> Result<(), String> {
        let put = |name: &str, text: String| std::fs::write(self.folder.join(name), text).map_err(|e| format!("{name}: {e}"));
        put("results.csv", self.table())?;
        put("results.html", self.page())
    }

    fn table(&self) -> String {
        let mut text = String::from("key,setting,value,has_now,card_ms,has_now_card_ms,difference_ms,halves_apart_ms,real_fps,has_now_real_fps,card_memory_mib,has_now_card_memory_mib,picture,has_now_picture\n");
        for row in &self.rows {
            let s = &self.subjects[row.subject];
            let base = self.base(row.subject);
            let numbers = match (row.is, base) {
                (Some(m), Some(b)) => format!("{:.3},{:.3},{:.3},{:.3},{:.2},{:.2},{},{}", m.card, b.card, m.card - b.card, m.apart, m.fps, b.fps, m.memory, b.memory),
                _ => ",,,,,,,".into(),
            };
            let of = |picture: Option<&String>| picture.cloned().unwrap_or_default();
            let before = self.bases.get(row.subject).and_then(|(_, picture)| picture.as_ref());
            text += &format!("{},\"{}\",{},{},{numbers},{},{}\n", s.key, label(s.key), row.value, s.has, of(row.picture.as_ref()), of(before));
        }
        text
    }

    /// The settings that change the most come first.
    fn page(&self) -> String {
        let difference = |row: &Row| Some(row.is?.card - self.base(row.subject)?.card);
        let most = |at: usize| self.rows.iter().filter(|r| r.subject == at).filter_map(difference).map(f64::abs).fold(0.0, f64::max);
        let mut order: Vec<_> = (0..self.subjects.len()).filter(|&at| self.rows.iter().any(|r| r.subject == at)).map(|at| (at, most(at))).collect();
        order.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut body = String::new();
        for (at, _) in order {
            let s = &self.subjects[at];
            let before = self.bases.get(at).and_then(|(_, picture)| picture.as_deref()).unwrap_or_default();
            let base = self.base(at);
            let now = base.map_or(String::new(), |b| format!(" &middot; {:.2} ms, {:.1} real FPS", b.card, b.fps));
            body += &format!("<section><h2>{}</h2><p>You have: <b>{}</b>{now}</p><table>\n", label(s.key), s.has);
            for row in self.rows.iter().filter(|r| r.subject == at) {
                let cells = match (row.is, base) {
                    (Some(m), Some(b)) => {
                        let d = m.card - b.card;
                        // (Less than the measures of the same thing are apart says nothing.)
                        let class = if d.abs() < b.apart.max(m.apart).max(0.1) { "same" } else if d < 0.0 { "less" } else { "more" };
                        format!("<td class={class}>{d:+.2} ms</td><td>{:.1} real FPS</td><td>{:+} MB</td>", m.fps, m.memory as i64 - b.memory as i64)
                    }
                    _ => "<td class=same colspan=3>not measured</td>".into(),
                };
                let picture = row.picture.as_deref().map_or(String::new(), |p| format!("<button data-a=\"{before}\" data-b=\"{p}\" data-t=\"{}: {} / {}\">Compare</button>", label(s.key), s.has, row.value));
                body += &format!("<tr><td>{}</td>{cells}<td>{picture}</td></tr>\n", row.value);
            }
            body += "</table></section>\n";
        }
        PAGE.replace("{{VERSION}}", panels::version()).replace("{{BODY}}", &body)
    }
}

/// Whether the picture is there.
fn taken(path: &Path) -> Result<bool, Broken> {
    pictures::want(path);
    let until = Instant::now() + PICTURE;
    while Instant::now() < until {
        match pictures::there(path) {
            Some(Ok(())) => return Ok(true),
            Some(Err(why)) => {
                tracing::warn!("settings test: {}: {why}", path.display());
                return Ok(false);
            }
            None => wait(LOOKS)?,
        }
    }
    Ok(false)
}

fn label(key: &str) -> &'static str {
    settings::label(key).unwrap_or("?")
}

const PAGE: &str = include_str!("settings_test.html");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_value_is_one_of_its_setting() {
        for (key, values) in SUBJECTS.iter().copied().chain([(HELD[0].0, &["off"][..]), (HELD[1].0, &["off"]), (HELD[2].0, &["off"]), (HELD[3].0, &["unlimited"])]) {
            assert_ne!(label(key), "?", "{key}");
            for value in values {
                assert!(settings::named(key, value).is_ok_and(|pick| pick.is_some()), "{key} = {value}");
            }
        }
    }

    #[test]
    fn what_a_setting_has_is_not_tried_again() {
        let all = subjects(|key| key == "tree_quality" || key == "heat_haze", |key| (key == "tree_quality").then(|| "high".into()));
        assert_eq!(all.iter().map(|s| (s.key, s.has.as_str(), s.values.clone())).collect::<Vec<_>>(), [("tree_quality", "high", vec!["low", "medium", "ultra"]), ("heat_haze", "?", vec!["off", "on"])]);
    }

    #[test]
    fn results_are_held_against_before_and_after() {
        let m = |card| Some(Measure { card, apart: 0.0, fps: 1000.0 / card, memory: 8000 });
        let subject = Subject { key: "tree_quality", has: "high".into(), values: vec!["low", "ultra"] };
        let row = |value, is| Row { subject: 0, value, is, picture: Some(format!("{value}.png")) };
        let held = Held(Vec::new());
        let test = Test { held: &held, folder: PathBuf::new(), subjects: vec![subject], bases: vec![(m(20.0), Some("a.png".into())), (m(22.0), None)], rows: vec![row("low", m(19.0)), row("ultra", None)] };
        let table = test.table();
        let lines: Vec<_> = table.lines().collect();
        assert_eq!(lines.len(), 3);
        assert!(lines[1].starts_with("tree_quality,\"Tree quality\",low,high,19.000,21.000,-2.000,"), "{}", lines[1]);
        assert!(lines.iter().all(|line| line.split(',').count() == 14), "{table}");
        let page = test.page();
        assert!(page.contains("-2.00 ms") && page.contains("not measured") && !page.contains("{{"));
        std::mem::forget(held);
    }
}
