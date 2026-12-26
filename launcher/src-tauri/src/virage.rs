//! VIrage: the same camera flight on every run, for numbers that can be compared.
//!
//! Downloads the official package (GPL-3.0-or-later, https://github.com/VIrage-bench/VIrage)
//! once, then runs it with the environment the Play button would use. VIrage starts the
//! chosen engine's program itself (Classic's `larp.exe`, Native's `void-game.exe`), plays a
//! new game in an empty data folder and writes `run.json`.
//! The way the launcher drives it follows VODKA's Benchmark page (GPL-3.0).
use super::{AppHandle, Config, Emitter, Launcher, Manager, Reply, benchmark, err, launch_inner, native, updater, validate};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    ffi::OsStr,
    fs,
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
    path::{Component, Path, PathBuf},
    process::{Command, Stdio},
    sync::{Mutex, atomic::{AtomicBool, Ordering}},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const VERSION: &str = "0.7.3";
const PACKAGE: &str = "virage-v0.7.3-win-x64";
const URL: &str = "https://github.com/VIrage-bench/VIrage/releases/download/v0.7.3/virage-v0.7.3-win-x64.zip";
// The digest GitHub publishes for this release file.
const SHA256: &str = "157326c0b9a89ea5d6f0e2a7c1322a75779559e3c521ba218e2f1e714ef6be3d";
const SIZE: u64 = 6_748_613;
const TITLE: &str = "7952987A";
/// Whole routes; the others are single zones.
const ROUTES: &[&str] = &["virage-reference", "atlantic", "atlantic-day-night"];
const ZONES: &[&str] = &["abismo-key-road", "vice-city-downtown-1", "atlantic-coast", "port-gellhorn-road", "jason-house", "fast-drive", "emerald-spring"];
/// What a variant may change.
const VARIANT_KEYS: &[&str] = &["LARP_RESOLUTION", "profile", "LARP_UPSCALER", "LARP_UPSCALER_SCALE", "LARP_DLSS_PRESET"];
/// Kept with every run, to show what it measured.
const SNAPSHOT: &[&str] = &["VOID_ENGINE", "LARP_RESOLUTION", "LARP_UPSCALER", "LARP_UPSCALER_SCALE", "LARP_DLSS_PRESET", "LARP_FRAME_RATE", "LARP_REFLEX", "LARP_DISPLAY_MODE", "LARP_SUBRENDER_WORKERS"];

static RUNNING: AtomicBool = AtomicBool::new(false);
struct Running;
impl Drop for Running {
    fn drop(&mut self) {
        RUNNING.store(false, Ordering::Release);
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Request {
    track: String,
    repeats: u8,
    warmup: bool,
    uncapped: bool,
    #[serde(default)]
    variants: Vec<BTreeMap<String, String>>,
    #[serde(default)]
    adapter: String,
}

/// `void.json` beside VIrage's own files. Times are in seconds.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Meta {
    batch: String,
    variant: usize,
    repeat: u8,
    warmup: bool,
    started: u64,
    duration: Option<u64>,
    track: String,
    status: String,
    message: Option<String>,
    settings: BTreeMap<String, String>,
    version: String,
    virage: String,
    adapter: String,
}

fn home(root: &Path) -> PathBuf {
    root.join("benchmark")
}
/// Releases before 2.0.1 kept the runs and VIrage in `forge/virage`. Moved, not copied; if that fails, they are left where they are.
pub(super) fn bring_runs(root: &Path) {
    let (old, new) = (root.join("forge").join("virage"), home(root));
    if old.is_dir() && !new.exists() {
        let _ = fs::rename(old, new);
    }
}
fn history(root: &Path) -> PathBuf {
    home(root).join("runs")
}
fn package(root: &Path) -> PathBuf {
    home(root).join(PACKAGE)
}
fn complete(dir: &Path) -> bool {
    ["virage.exe", "tools/virage.dll", "manifest.json"].iter().all(|f| dir.join(f).is_file())
}
fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}
fn say(app: &AppHandle, text: &str) {
    let _ = app.emit("void-virage-progress", text);
    let _ = app.emit("void-log", format!("[VIrage] {text}"));
}

fn install(app: &AppHandle, root: &Path) -> Reply<PathBuf> {
    use sha2::{Digest, Sha256};
    let dir = package(root);
    if complete(&dir) {
        return Ok(dir);
    }
    if dir.exists() {
        return Err(format!("VIrage is incomplete, an antivirus may have removed a file. Delete {} and start again.", dir.display()));
    }
    say(app, "Downloading VIrage…");
    let parent = home(root);
    fs::create_dir_all(&parent).map_err(err)?;
    let client = reqwest::blocking::Client::builder()
        .https_only(true)
        .user_agent(format!("VOID/{}", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(300))
        .build()
        .map_err(err)?;
    let mut response = client.get(URL).send().and_then(|r| r.error_for_status()).map_err(|e| format!("VIrage did not download: {e}"))?;
    let (mut archive, mut hash, mut size) = (tempfile::tempfile_in(&parent).map_err(err)?, Sha256::new(), 0u64);
    let mut block = [0u8; 64 * 1024];
    loop {
        if benchmark::cancelled() {
            return Err("Cancelled".into());
        }
        let n = response.read(&mut block).map_err(|e| format!("VIrage did not download: {e}"))?;
        if n == 0 {
            break;
        }
        size += n as u64;
        if size > SIZE {
            break;
        }
        hash.update(&block[..n]);
        archive.write_all(&block[..n]).map_err(err)?;
    }
    if size != SIZE || format!("{:x}", hash.finalize()) != SHA256 {
        return Err("The VIrage download does not match the published release. Nothing was installed.".into());
    }
    archive.seek(SeekFrom::Start(0)).map_err(err)?;
    let stage = tempfile::Builder::new().prefix("unpack-").tempdir_in(&parent).map_err(err)?;
    zip::ZipArchive::new(archive).map_err(err)?.extract(stage.path()).map_err(err)?;
    let unpacked = stage.path().join(PACKAGE);
    if !complete(&unpacked) {
        return Err("The VIrage archive is incomplete.".into());
    }
    fs::rename(unpacked, &dir).map_err(err)?;
    Ok(dir)
}

/// The settings a configuration runs with. Generated frames would inflate the
/// result, so frame generation is always off. The saved settings are not changed.
fn configuration(base: &Config, variant: Option<&BTreeMap<String, String>>, uncapped: bool) -> Reply<Config> {
    let mut c = base.clone();
    for (key, value) in variant.into_iter().flatten() {
        if !VARIANT_KEYS.contains(&key.as_str()) {
            return Err("Unknown benchmark setting".into());
        }
        if key == "profile" {
            c.profile = value.clone();
        } else {
            c.values.insert(key.clone(), value.clone());
        }
    }
    for (key, value) in [("LARP_FRAME_GENERATOR", "off"), ("LARP_FRAME_GENERATION", "off"), ("LARP_MFG_UNLOCKER", "0"), ("VOID_PIPELINE_STARTUP", "full")] {
        c.values.insert(key.into(), value.into());
    }
    c.optional.insert("LARP_FG_CAMERA".into(), false);
    if uncapped {
        c.values.insert("LARP_FRAME_RATE".into(), "unlimited".into());
    }
    validate(&c)?;
    if native::chosen(&c) {
        native::runs_with(&c)?;
        return Ok(c);
    }
    // At these sizes Classic keeps code of its own where VIrage 0.7.3 needs to put some.
    if c.values.get("LARP_RESOLUTION").is_some_and(|r| matches!(r.as_str(), "3440x1440" | "5120x1440")) {
        return Err("With the Classic engine, VIrage 0.7.3 can't run at an ultrawide resolution. Choose a 16:9 one for the benchmark.".into());
    }
    Ok(c)
}

fn snapshot(c: &Config) -> BTreeMap<String, String> {
    let mut out = BTreeMap::from([("profile".to_owned(), c.profile.clone())]);
    for key in SNAPSHOT {
        if let Some(value) = c.values.get(*key) {
            out.insert((*key).to_owned(), value.clone());
        }
    }
    out
}

/// Play's engine arguments between `--execute` and the game's own.
fn engine_args(play: &Command) -> Vec<String> {
    play.get_args()
        .filter_map(OsStr::to_str)
        .skip_while(|a| *a != "--execute")
        .skip(1)
        .take_while(|a| *a != "--")
        .map(|a| format!("--arg={a}"))
        .collect()
}

/// The engine's program with Play's environment, and what VIrage has to know of it.
struct Play {
    cmd: Command,
    game: PathBuf,
    cache: PathBuf,
    /// How the names of its variables begin.
    prefix: &'static str,
}
fn variable(cmd: &Command, name: &str) -> Option<PathBuf> {
    cmd.get_envs().find(|(k, _)| *k == name).and_then(|(_, v)| v).map(PathBuf::from)
}
fn classic(app: &AppHandle, state: &Launcher, config: &Config, run: &benchmark::Run) -> Reply<Play> {
    launch_inner(app.clone(), state, config.clone(), false, Some(run))?;
    let cmd = run.plan.lock().map_err(err)?.take().ok_or("The Play command was not prepared")?;
    let game = cmd.get_args().nth(1).map(PathBuf::from).ok_or("The Play command has no game")?;
    let cache = variable(&cmd, "LARP_CACHE_DIR").ok_or("The Play command has no cache")?;
    Ok(Play { cmd, game, cache, prefix: "LARP_" })
}
/// `ready`: the shaders were prepared in this series already. Nothing: it was stopped meanwhile.
fn native_engine(app: &AppHandle, state: &Launcher, config: &Config, run: &benchmark::Run, place: &Path, ready: bool) -> Reply<Option<Play>> {
    let (warm, cmd) = native::for_benchmark(state, config, run, place)?;
    if !ready {
        say(app, "Preparing the Native engine…");
        let why = std::sync::Arc::new(Mutex::new(None));
        let (out, cannot) = (app.clone(), why.clone());
        let line = move |line: &str| match (warmed(line), line.strip_prefix("VOID_NATIVE_CANNOT ")) {
            (Some(text), _) => {
                let _ = out.emit("void-virage-progress", text);
            }
            (_, Some(text)) => *cannot.lock().unwrap_or_else(|e| e.into_inner()) = Some(text.to_owned()),
            _ => {
                let _ = out.emit("void-log", line);
            }
        };
        match supervise(warm, place, line, benchmark::cancelled)? {
            None => return Ok(None),
            Some(0) => {}
            Some(code) => {
                let why = why.lock().unwrap_or_else(|e| e.into_inner()).take();
                return Err(format!("The Native engine could not be prepared: {}", why.unwrap_or_else(|| format!("it ended with {code}"))));
            }
        }
    }
    let game = PathBuf::from(config.game.trim().trim_matches('"')).join("game_scarlett_master.exe");
    let cache = variable(&cmd, "DARNER_CACHE_DIR").ok_or("The Play command has no cache")?;
    Ok(Some(Play { cmd, game, cache, prefix: "DARNER_" }))
}
/// `VOID_WARM step=1 steps=2 done=5 total=10`, in words.
fn warmed(line: &str) -> Option<String> {
    let line = line.strip_prefix("VOID_WARM ")?;
    let of = |key: &str| line.split_whitespace().find_map(|part| part.strip_prefix(key)?.strip_prefix('=')?.parse::<u64>().ok());
    let (step, steps, done, total) = (of("step")?, of("steps")?, of("done")?, of("total")?);
    let step = if steps > 1 { format!(" (step {step} of {steps})") } else { String::new() };
    Some(format!("Preparing shaders{step}: {} %", done * 100 / total.max(1)))
}

struct Places<'a> {
    package: &'a Path,
    track: &'a Path,
    engine: &'a Path,
    game: &'a Path,
    settings: &'a Path,
    cache: &'a Path,
    mods: &'a Path,
    list: &'a Path,
    prefix: &'a str,
}
/// VIrage's command line, with the environment of `play`.
fn runner(play: &Command, p: &Places, out: &Path) -> Command {
    let mut cmd = Command::new(p.package.join("virage.exe"));
    for (key, value) in play.get_envs() {
        match value {
            Some(value) => cmd.env(key, value),
            None => cmd.env_remove(key),
        };
    }
    // The engine loads VIrage's DLL from the list, before the game's code runs. The copy
    // the runner puts in its mods folder stays unused, so it can always be removed.
    cmd.env("VOID_MOD_LIST", p.list).env_remove("BENCHMARK_BOOT_FALLBACK").env_remove("VIRAGE_SCOUT");
    cmd.current_dir(p.package)
        .arg("--track").arg(p.track)
        .arg("--executable").arg(p.engine)
        .arg("--game").arg(p.game)
        .arg("--title-settings").arg(p.settings)
        .arg("--runs").arg(out)
        .arg("--cache").arg(p.cache)
        .arg("--mods-dir").arg(p.mods)
        .args(["--env-prefix", p.prefix, "--startup-timeout", "1800"])
        .args(engine_args(play));
    cmd
}

#[cfg(windows)]
mod job {
    use std::{ffi::c_void, io, os::windows::{io::{AsRawHandle, FromRawHandle, OwnedHandle}, process::CommandExt}, process::{Child, Command}};
    type Handle = *mut c_void;
    #[repr(C)]
    #[derive(Default)]
    struct Limits {
        process_time: i64, job_time: i64, flags: u32, min_set: usize, max_set: usize, active: u32, affinity: usize, priority: u32, scheduling: u32,
        io: [u64; 6], process_memory: usize, job_memory: usize, peak_process: usize, peak_job: usize,
    }
    #[repr(C)]
    #[derive(Default)]
    struct Thread { size: u32, usage: u32, id: u32, owner: u32, base: i32, delta: i32, flags: u32 }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateJobObjectW(security: *const c_void, name: *const u16) -> Handle;
        fn SetInformationJobObject(job: Handle, class: i32, info: *const c_void, size: u32) -> i32;
        fn AssignProcessToJobObject(job: Handle, process: Handle) -> i32;
        fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> Handle;
        fn Thread32First(snapshot: Handle, entry: *mut Thread) -> i32;
        fn Thread32Next(snapshot: Handle, entry: *mut Thread) -> i32;
        fn OpenThread(access: u32, inherit: i32, id: u32) -> Handle;
        fn ResumeThread(thread: Handle) -> u32;
    }
    /// Closing it ends every process in it.
    pub(super) struct Job(#[allow(dead_code)] OwnedHandle);

    fn owned(h: Handle) -> io::Result<OwnedHandle> {
        if h.is_null() || h as isize == -1 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: a valid handle this process has just been given.
        Ok(unsafe { OwnedHandle::from_raw_handle(h) })
    }
    fn resume(pid: u32) -> io::Result<()> {
        // SAFETY: a thread snapshot; `entry` has the size the API asks for.
        unsafe {
            let threads = owned(CreateToolhelp32Snapshot(4, 0))?;
            let size = size_of::<Thread>() as u32;
            let mut entry = Thread { size, ..Default::default() };
            let mut more = Thread32First(threads.as_raw_handle(), &mut entry);
            while more != 0 {
                if entry.owner == pid {
                    let thread = owned(OpenThread(2, 0, entry.id))?;
                    return if ResumeThread(thread.as_raw_handle()) == u32::MAX { Err(io::Error::last_os_error()) } else { Ok(()) };
                }
                entry.size = size;
                more = Thread32Next(threads.as_raw_handle(), &mut entry);
            }
        }
        Err(io::Error::other("its first thread was not found"))
    }
    /// Starts `cmd` in a job of its own: the runner, the engine and what they start
    /// end together, also when the launcher itself is closed.
    pub(super) fn spawn(cmd: &mut Command) -> io::Result<(Child, Job)> {
        // SAFETY: plain calls with a structure of the documented layout.
        let job = unsafe {
            let job = owned(CreateJobObjectW(std::ptr::null(), std::ptr::null()))?;
            let limits = Limits { flags: 0x2000, ..Default::default() };
            if SetInformationJobObject(job.as_raw_handle(), 9, (&raw const limits).cast(), size_of::<Limits>() as u32) == 0 {
                return Err(io::Error::last_os_error());
            }
            job
        };
        // No window, and suspended until it is in the job.
        cmd.creation_flags(0x0800_0000 | 0x4);
        let mut child = cmd.spawn()?;
        // SAFETY: both handles are alive.
        let joined = if unsafe { AssignProcessToJobObject(job.as_raw_handle(), child.as_raw_handle()) } == 0 { Err(io::Error::last_os_error()) } else { resume(child.id()) };
        if let Err(e) = joined {
            let _ = child.kill();
            let _ = child.wait();
            return Err(e);
        }
        Ok((child, Job(job)))
    }
}

/// Runs to the end, or until `stop`. Gives the exit code, or `None` when stopped.
#[cfg(windows)]
fn supervise(mut cmd: Command, dir: &Path, line: impl Fn(&str) + Send + Sync + 'static, stop: impl Fn() -> bool) -> Reply<Option<i32>> {
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).env("PYTHONUNBUFFERED", "1");
    let (mut child, job) = job::spawn(&mut cmd).map_err(|e| format!("{} did not start: {e}", Path::new(cmd.get_program()).file_name().unwrap_or_default().to_string_lossy()))?;
    let line = std::sync::Arc::new(line);
    let mut readers = Vec::new();
    let streams: [(Option<Box<dyn Read + Send>>, &str); 2] = [
        (child.stdout.take().map(|s| Box::new(s) as Box<dyn Read + Send>), "runner.log"),
        (child.stderr.take().map(|s| Box::new(s) as Box<dyn Read + Send>), "runner-errors.log"),
    ];
    for (stream, name) in streams {
        let (Some(stream), mut file, line) = (stream, fs::File::create(dir.join(name)).map_err(err)?, line.clone()) else { continue };
        readers.push(thread::spawn(move || {
            let (mut reader, mut bytes) = (BufReader::new(stream), Vec::new());
            while reader.read_until(b'\n', &mut bytes).is_ok_and(|n| n > 0) {
                let _ = file.write_all(&bytes);
                let text = String::from_utf8_lossy(&bytes);
                if !text.trim().is_empty() {
                    line(text.trim());
                }
                bytes.clear();
            }
        }));
    }
    let code = loop {
        if stop() {
            drop(job);
            child.wait().map_err(err)?;
            break None;
        }
        if let Some(status) = child.try_wait().map_err(err)? {
            // Whatever the runner left behind ends with the job.
            drop(job);
            break Some(status.code().unwrap_or(-1));
        }
        thread::sleep(Duration::from_millis(200));
    };
    for reader in readers {
        let _ = reader.join();
    }
    Ok(code)
}
#[cfg(not(windows))]
fn supervise(_: Command, _: &Path, _: impl Fn(&str) + Send + Sync + 'static, _: impl Fn() -> bool) -> Reply<Option<i32>> {
    Err("VIrage requires Windows".into())
}

fn write_meta(dir: &Path, meta: &Meta) -> Reply<()> {
    let mut file = tempfile::NamedTempFile::new_in(dir).map_err(err)?;
    serde_json::to_writer_pretty(&mut file, meta).map_err(err)?;
    file.persist(dir.join("void.json")).map_err(err)?;
    Ok(())
}
fn folders(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect()
}
/// VIrage's own report: it makes one folder for each run.
fn report(dir: &Path) -> Option<Value> {
    folders(dir).into_iter().find_map(|d| serde_json::from_slice(&fs::read(d.join("run.json")).ok()?).ok())
}
/// What the run came to: (status, what to tell the user).
fn outcome(code: Option<i32>, report: Option<&Value>) -> (&'static str, Option<String>) {
    let reason = report.and_then(|r| r["reason"].as_str()).map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned);
    match (code, report.and_then(|r| r["status"].as_str())) {
        (None, _) | (_, Some("cancelled")) => ("cancelled", None),
        (Some(0), Some("complete")) => ("complete", None),
        (_, Some("contaminated")) => ("contaminated", Some(reason.unwrap_or_else(|| "Other programs used too much of the CPU or graphics card.".into()))),
        (Some(code), _) => {
            let failure = report.and_then(|r| r["failure"]["code"].as_str());
            let why = reason.unwrap_or_else(|| "VIrage wrote no report. Open the run folder and look in runner-errors.log.".into());
            ("failed", Some(format!("{why} ({}, exit {code})", failure.unwrap_or("no report"))))
        }
    }
}
fn numbers(v: &Value) -> Value {
    if v["fps_mean"].is_number() { json!({"fps": v["fps_mean"], "p95": v["frametime_p95_ms"], "p99": v["frametime_p99_ms"]}) } else { Value::Null }
}

#[tauri::command]
pub(super) async fn virage_history(app: AppHandle) -> Reply<Value> {
    tauri::async_runtime::spawn_blocking(move || Ok(overview(&app.state::<Launcher>().root))).await.map_err(err)?
}
fn overview(root: &Path) -> Value {
    let active = RUNNING.load(Ordering::Acquire);
    let mut runs: Vec<(u64, Value)> = folders(&history(root))
        .into_iter()
        .filter_map(|dir| {
            let mut meta: Meta = serde_json::from_slice(&fs::read(dir.join("void.json")).ok()?).ok()?;
            if meta.status == "running" && !active {
                meta.status = "interrupted".into();
            }
            let saved = report(&dir).unwrap_or(Value::Null);
            let passes: Vec<Value> = saved["passes"].as_array().into_iter().flatten().map(|p| json!({"name": p["name"], "numbers": numbers(&p["summary"])})).collect();
            let mut out = serde_json::to_value(&meta).ok()?;
            out["id"] = json!(dir.file_name()?.to_str()?);
            out["trackHash"] = saved["track"]["sha256"].clone();
            out["numbers"] = numbers(&saved["summary"]);
            out["passes"] = json!(passes);
            Some((meta.started, out))
        })
        .collect();
    runs.sort_by(|a, b| b.0.cmp(&a.0));
    json!({"active": active, "installed": complete(&package(root)), "version": VERSION, "runs": runs.into_iter().map(|r| r.1).collect::<Vec<_>>()})
}

fn run_folder(root: &Path, id: &str) -> Reply<PathBuf> {
    let mut parts = Path::new(id).components();
    let plain = matches!(parts.next(), Some(Component::Normal(n)) if n == id) && parts.next().is_none() && id.starts_with("run-");
    let dir = history(root).join(id);
    if !plain || !fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir()) || !dir.join("void.json").is_file() {
        return Err("Benchmark run not found".into());
    }
    Ok(dir)
}
#[tauri::command]
pub(super) fn virage_open(state: super::State<Launcher>, id: String) -> Reply<()> {
    Command::new("explorer.exe").arg(run_folder(&state.root, &id)?).spawn().map_err(err)?;
    Ok(())
}
#[tauri::command]
pub(super) async fn virage_delete(app: AppHandle, id: String) -> Reply<()> {
    tauri::async_runtime::spawn_blocking(move || {
        if RUNNING.load(Ordering::Acquire) {
            return Err("Wait for the benchmark to finish".into());
        }
        fs::remove_dir_all(run_folder(&app.state::<Launcher>().root, &id)?).map_err(err)
    }).await.map_err(err)?
}
#[tauri::command]
pub(super) fn virage_link() -> Reply<()> {
    Command::new("explorer.exe").arg("https://github.com/VIrage-bench/VIrage").spawn().map_err(err)?;
    Ok(())
}
/// Saves the picture of a comparison where the user chose.
#[tauri::command]
pub(super) fn virage_save(path: String, png: String) -> Reply<()> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD.decode(png).map_err(err)?;
    let path = PathBuf::from(path);
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") || !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")) {
        return Err("Save the picture as a .png file".into());
    }
    fs::write(path, bytes).map_err(err)
}
#[tauri::command]
pub(super) async fn virage_start(app: AppHandle, config: Config, request: Request) -> Reply<String> {
    tauri::async_runtime::spawn_blocking(move || series(&app, &config, &request)).await.map_err(err)?
}

fn series(app: &AppHandle, config: &Config, request: &Request) -> Reply<String> {
    // Holds the guard: Play, updates and cache changes stay blocked, and Stop works.
    let _guard = benchmark::begin()?;
    RUNNING.store(true, Ordering::Release);
    let _running = Running;
    let track = request.track.as_str();
    if !(ROUTES.contains(&track) || ZONES.contains(&track)) || !matches!(request.repeats, 1 | 3 | 5) || request.variants.len() > 3 {
        return Err("Invalid benchmark".into());
    }
    let state = app.state::<Launcher>();
    updater::no_running().map_err(|_| "Close the game and any other VOID window first.")?;
    let configs = std::iter::once(None).chain(request.variants.iter().map(Some)).map(|v| configuration(config, v, request.uncapped)).collect::<Reply<Vec<_>>>()?;
    let package = install(app, &state.root)?;
    let track_file = package.join(if ROUTES.contains(&track) { "tracks" } else { "tracks/zones" }).join(format!("{track}.toml"));
    let dll = package.join("tools").join("virage.dll");
    let runs = history(&state.root);
    fs::create_dir_all(&runs).map_err(err)?;
    let scratch = tempfile::Builder::new().prefix("void-virage-").tempdir_in(&state.root).map_err(err)?;
    let batch = now().to_string();
    let total = configs.len() * usize::from(request.repeats + u8::from(request.warmup));
    let (mut number, mut finished, mut disturbed, mut ready) = (0, 0, 0, false);
    for (variant, config) in configs.into_iter().enumerate() {
        // The run's own copies: nothing the player has is written to.
        let place = scratch.path().join(variant.to_string());
        let (settings, mods, list) = (place.join(TITLE), place.join("mods"), place.join("mods.txt"));
        fs::create_dir_all(&settings).map_err(err)?;
        let own = state.data.join(TITLE).join("settings.ini");
        if own.is_file() { fs::copy(own, settings.join("settings.ini")).map(|_| ()) } else { fs::write(settings.join("settings.ini"), "[picture]\n") }.map_err(err)?;
        fs::write(&list, format!("{}\n", dll.display())).map_err(err)?;
        let controls_ini = place.join("controls.ini");
        if state.root.join("controls.ini").is_file() {
            fs::copy(state.root.join("controls.ini"), &controls_ini).map_err(err)?;
        }
        let run = benchmark::Run {
            data: place.join("data"), launch_ini: place.join("launch.ini"), controls_ini, plan: Mutex::new(None),
        };
        let Play { cmd: play, game, cache, prefix } = if native::chosen(&config) {
            let Some(play) = native_engine(app, &state, &config, &run, &place, ready)? else { return Ok("Benchmark stopped".into()) };
            ready = true;
            play
        } else {
            classic(app, &state, &config, &run)?
        };
        for repeat in u8::from(!request.warmup)..=request.repeats {
            if benchmark::cancelled() {
                break;
            }
            number += 1;
            let label = format!("Run {number} of {total}{}", if repeat == 0 { ", warm-up" } else { "" });
            say(app, &format!("{label}: starting the game"));
            let dir = tempfile::Builder::new().prefix("run-").tempdir_in(&runs).map_err(err)?.keep();
            // Fresh for each run: VIrage refuses a folder that still holds its DLL.
            let mods = mods.join(repeat.to_string());
            fs::create_dir_all(&mods).map_err(err)?;
            let cmd = runner(&play, &Places { package: &package, track: &track_file, engine: Path::new(play.get_program()), game: &game, settings: &settings, cache: &cache, mods: &mods, list: &list, prefix }, &dir);
            let mut meta = Meta {
                batch: batch.clone(), variant, repeat, warmup: repeat == 0, started: now(), duration: None, track: track.into(), status: "running".into(), message: None,
                settings: snapshot(&config), version: env!("CARGO_PKG_VERSION").into(), virage: VERSION.into(), adapter: request.adapter.clone(),
            };
            write_meta(&dir, &meta)?;
            let (out, prefix) = (app.clone(), label.clone());
            let ended = supervise(cmd, &dir, move |line| say(&out, &format!("{prefix}: {line}")), benchmark::cancelled);
            let saved = report(&dir);
            let (status, message) = match &ended {
                Ok(code) => outcome(*code, saved.as_ref()),
                Err(e) => ("failed", Some(e.clone())),
            };
            (meta.status, meta.message, meta.duration) = (status.into(), message.clone(), Some(now().saturating_sub(meta.started)));
            write_meta(&dir, &meta)?;
            match status {
                "complete" => finished += usize::from(!meta.warmup),
                "contaminated" => disturbed += usize::from(!meta.warmup),
                "cancelled" => return Ok("Benchmark stopped".into()),
                _ => return Err(format!("{label} failed. {}", message.unwrap_or_default())),
            }
        }
        if benchmark::cancelled() {
            return Ok("Benchmark stopped".into());
        }
    }
    let text = format!("Benchmark finished: {finished} good {}{}", if finished == 1 { "run" } else { "runs" }, if disturbed > 0 { format!(", {disturbed} disturbed by other programs") } else { String::new() });
    say(app, &text);
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn config() -> Config {
        super::super::default_config(Path::new("nowhere"))
    }

    #[test]
    fn every_configuration_measures_rendered_frames_only() {
        let base = config();
        assert_ne!(base.values["LARP_FRAME_GENERATOR"], "off");
        let c = configuration(&base, None, false).unwrap();
        assert_eq!((c.values["LARP_FRAME_GENERATOR"].as_str(), c.values["LARP_FRAME_GENERATION"].as_str()), ("off", "off"));
        let mut capped = base.clone();
        capped.values.insert("LARP_FRAME_RATE".into(), "60".into());
        assert_eq!(configuration(&capped, None, false).unwrap().values["LARP_FRAME_RATE"], "60");
        assert_eq!(configuration(&capped, None, true).unwrap().values["LARP_FRAME_RATE"], "unlimited");
        let variant = BTreeMap::from([("profile".to_owned(), "series-s".to_owned()), ("LARP_UPSCALER_SCALE".to_owned(), "balanced".to_owned())]);
        let c = configuration(&base, Some(&variant), true).unwrap();
        assert_eq!((c.profile.as_str(), c.values["LARP_UPSCALER_SCALE"].as_str()), ("series-s", "balanced"));
        assert!(configuration(&base, Some(&BTreeMap::from([("LARP_LOG".to_owned(), "x".to_owned())])), true).is_err());
        // Ultrawide is Native's alone.
        let at = |engine: &str, size: &str| {
            let mut c = base.clone();
            c.values.insert(native::KEY.into(), engine.into());
            configuration(&c, Some(&BTreeMap::from([("LARP_RESOLUTION".to_owned(), size.to_owned())])), true).is_ok()
        };
        assert_eq!([at("native", "3440x1440"), at("classic", "3440x1440"), at("native", "2560x1080"), at("classic", "2560x1080")], [true, false, false, true]);
    }
    #[test]
    fn the_shaders_progress_is_said_in_words() {
        assert_eq!(warmed("VOID_WARM step=2 steps=2 done=5 total=20").as_deref(), Some("Preparing shaders (step 2 of 2): 25 %"));
        assert_eq!(warmed("VOID_WARM step=1 steps=1 done=3 total=3").as_deref(), Some("Preparing shaders: 100 %"));
        assert_eq!([warmed("native         every shader is ready"), warmed("VOID_WARM step=1")], [None, None]);
    }
    #[test]
    fn the_runner_gets_plays_environment_and_arguments() {
        let mut play = Command::new("larp.exe");
        play.args(["run", "C:\\g\\game_scarlett_master.exe", "--execute", "--console", "series-x", "--", "-skipToIIS"]);
        play.env("LARP_REFLEX", "boost").env_remove("LARP_AGILITY");
        assert_eq!(engine_args(&play), ["--arg=--console", "--arg=series-x"]);
        let p = Path::new("p");
        let cmd = runner(&play, &Places { package: p, track: p, engine: p, game: p, settings: p, cache: p, mods: p, list: Path::new("list.txt"), prefix: "LARP_" }, p);
        let env = |k: &str| cmd.get_envs().find(|(n, _)| *n == k).map(|(_, v)| v.and_then(OsStr::to_str));
        assert_eq!(env("LARP_REFLEX"), Some(Some("boost")));
        assert_eq!(env("LARP_AGILITY"), Some(None));
        assert_eq!(env("VOID_MOD_LIST"), Some(Some("list.txt")));
        assert!(cmd.get_args().any(|a| a == "--arg=series-x") && !cmd.get_args().any(|a| a == "-skipToIIS"));
    }
    #[test]
    fn runs_of_older_releases_are_brought_over_once() {
        let root = tempfile::tempdir().unwrap();
        let old = root.path().join("forge/virage/runs/run-1");
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("meta.json"), "1").unwrap();
        bring_runs(root.path());
        assert_eq!(fs::read_to_string(history(root.path()).join("run-1/meta.json")).unwrap(), "1");
        // An older release used again in between never overwrites the runs here.
        fs::create_dir_all(&old).unwrap();
        bring_runs(root.path());
        assert!(old.is_dir() && history(root.path()).join("run-1/meta.json").is_file());
    }
    #[test]
    fn results_are_told_apart() {
        assert_eq!(outcome(Some(0), Some(&json!({"status":"complete"}))).0, "complete");
        assert_eq!(outcome(Some(3), Some(&json!({"status":"contaminated"}))).0, "contaminated");
        assert_eq!(outcome(None, None).0, "cancelled");
        let (status, text) = outcome(Some(10), Some(&json!({"status":"failed","reason":"the camera froze","failure":{"code":"scenario_error"}})));
        assert_eq!((status, text.unwrap().as_str()), ("failed", "the camera froze (scenario_error, exit 10)"));
        assert_eq!(outcome(Some(2), None).0, "failed");
    }
    #[test]
    fn history_reads_runs_and_refuses_other_folders() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let dir = history(root).join("run-a");
        fs::create_dir_all(dir.join("20261223T1-x")).unwrap();
        let meta = Meta { batch: "1".into(), variant: 0, repeat: 1, warmup: false, started: 5, duration: None, track: "atlantic".into(), status: "running".into(), message: None, settings: BTreeMap::new(), version: "1".into(), virage: VERSION.into(), adapter: String::new() };
        write_meta(&dir, &meta).unwrap();
        fs::write(dir.join("20261223T1-x/run.json"), r#"{"track":{"sha256":"ab"},"summary":{"fps_mean":40.5,"frametime_p95_ms":28.0,"frametime_p99_ms":31.0},"passes":[{"name":"one","summary":null}]}"#).unwrap();
        let v = overview(root);
        assert_eq!((&v["runs"][0]["status"], &v["runs"][0]["numbers"]["fps"], &v["runs"][0]["trackHash"]), (&json!("interrupted"), &json!(40.5), &json!("ab")));
        assert!(v["runs"][0]["passes"][0]["numbers"].is_null());
        assert!(run_folder(root, "run-a").is_ok());
        for bad in ["", "..", "run-b", "run-a/20261223T1-x", "run-a\\..", "C:run-a"] {
            assert!(run_folder(root, bad).is_err(), "{bad}");
        }
    }
    #[cfg(windows)]
    #[test]
    fn the_whole_process_tree_ends_when_stopped() {
        let dir = tempfile::tempdir().unwrap();
        let mut cmd = Command::new("cmd.exe");
        cmd.args(["/c", "echo hello& exit 3"]);
        let seen = std::sync::Arc::new(Mutex::new(Vec::new()));
        let lines = seen.clone();
        assert_eq!(supervise(cmd, dir.path(), move |l| lines.lock().unwrap().push(l.to_owned()), || false).unwrap(), Some(3));
        assert_eq!(*seen.lock().unwrap(), ["hello"]);
        assert_eq!(fs::read_to_string(dir.path().join("runner.log")).unwrap().trim(), "hello");
        // The inner ping would hold the output open for 30 seconds if it lived on.
        let started = std::time::Instant::now();
        let mut cmd = Command::new("cmd.exe");
        cmd.args(["/c", "cmd /c ping -n 30 127.0.0.1"]);
        assert_eq!(supervise(cmd, dir.path(), |_| (), move || started.elapsed() > Duration::from_secs(1)).unwrap(), None);
        assert!(started.elapsed() < Duration::from_secs(10));
    }
}
