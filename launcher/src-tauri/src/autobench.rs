//! Experimental unattended Forge queue. All runs use independent copies of one save snapshot.
use super::{AppHandle, Config, Emitter, Launcher, Manager, Reply, err, launch_inner, updater};
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub(super) static ACTIVE: AtomicBool = AtomicBool::new(false);
static CANCEL: AtomicBool = AtomicBool::new(false);
struct Guard;
impl Drop for Guard {
    fn drop(&mut self) {
        ACTIVE.store(false, Ordering::Release);
    }
}
pub(super) struct Run {
    /// The user's own Play settings, launched as Play launches them.
    pub play: bool,
    pub shader79: u8,
    pub tile_queue: bool,
    pub tiles80: bool,
    pub fence_mode: &'static str,
    pub gpu_timing: bool,
    pub async_mode: &'static str,
    pub data: PathBuf,
    pub control: PathBuf,
    pub log: PathBuf,
    pub launch_ini: PathBuf,
    pub controls_ini: PathBuf,
}
const BASE: &str = "schedule-async-5-off-lpt-dynamic-nosleep";
fn defaults() -> Reply<std::collections::BTreeMap<String, String>> {
    serde_json::from_str(include_str!("autobench_profiles.json")).map_err(err)
}
fn paired(code: &str) -> Option<(&'static str, &'static str)> {
    match code {
        "PLAY" => Some(("PLAY","play")),
        "V80C" | "V80" => Some(("T","8-off")),
        // As its runs before the paired queue: five workers, async off.
        "V77" => Some(("V77","5-off")),
        "V79C" | "V79L" | "V79R" | "V79" => Some(("T","8-off")),
        "V78" | "V78C" | "V78P" | "V78Q" => Some(("T","5-on")),
        "V78B" | "V78D" => Some(("T","8-off")),
        "A" => Some(("T","5-on")),
        "B" => Some(("T","5-off")),
        "C" => Some(("V72","5-on")),
        "D" => Some(("V72","5-off")),
        "E" => Some(("V73","5-on")),
        "F" => Some(("V73","5-off")),
        "G" => Some(("V74","5-on")),
        "H" => Some(("V74","5-off")),
        "I" => Some(("V75","5-on")),
        "J" => Some(("V75","5-off")),
        "K" => Some(("V76","5-on")),
        "L" => Some(("V76","5-off")),
        "M" => Some(("V71","5-on")),
        "N" => Some(("V71","5-off")),
        "O" => Some(("V64N","5-on")),
        "P" => Some(("V64N","5-off")),
        "Q" => Some(("V64S","5-on")),
        "R" => Some(("V64S","5-off")),
        "S" => Some(("V65L","5-on")),
        "T" => Some(("V65L","5-off")),
        "U" => Some(("V66","5-on")),
        "V" => Some(("V66","5-off")),
        "W" => Some(("V67","5-on")),
        "X" => Some(("V67","5-off")),
        "Y" => Some(("V68","5-on")),
        "Z" => Some(("V68","5-off")),
        _ => None,
    }
}
fn mode(code: &str) -> Option<String> {
    defaults().ok()?.get(code).cloned()
}

fn is_reparse(p: &Path) -> Reply<bool> {
    let m = fs::symlink_metadata(p).map_err(err)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return Ok(true);
        }
    }
    Ok(m.file_type().is_symlink())
}
fn copy_tree(src: &Path, dst: &Path) -> Reply<()> {
    if is_reparse(src)? {
        return Err(format!(
            "Refusing redirected benchmark source: {}",
            src.display()
        ));
    }
    let m = fs::metadata(src).map_err(err)?;
    if m.is_dir() {
        fs::create_dir_all(dst).map_err(err)?;
        for e in fs::read_dir(src).map_err(err)? {
            let e = e.map_err(err)?;
            copy_tree(&e.path(), &dst.join(e.file_name()))?;
        }
    } else if m.is_file() {
        fs::copy(src, dst).map_err(err)?;
    } else {
        return Err("Unsupported file in data directory".into());
    }
    Ok(())
}
fn tree_bytes(path:&Path)->Reply<u64>{
    if is_reparse(path)?{return Err(format!("Refusing redirected benchmark source: {}",path.display()))}
    let m=fs::metadata(path).map_err(err)?;
    if m.is_file(){return Ok(m.len())}
    if !m.is_dir(){return Err("Unsupported data entry".into())}
    let mut bytes=0u64;
    for e in fs::read_dir(path).map_err(err)? {
        bytes=bytes.checked_add(tree_bytes(&e.map_err(err)?.path())?).ok_or("Benchmark data size overflow")?;
    }
    Ok(bytes)
}
#[cfg(windows)]
fn check_space(path:&Path,need:u64)->Reply<()> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name="kernel32")]
    unsafe extern "system" {fn GetDiskFreeSpaceExW(directory:*const u16,available:*mut u64,total:*mut u64,free:*mut u64)->i32;}
    let p:Vec<u16>=path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut available=0u64;
    if unsafe{GetDiskFreeSpaceExW(p.as_ptr(),&mut available,std::ptr::null_mut(),std::ptr::null_mut())}==0{
        return Err(format!("Cannot check AutoBench free disk space: {}",std::io::Error::last_os_error()))
    }
    if available<need{return Err(format!("AutoBench needs at least {:.1} GiB free on the VOID data drive; {:.1} GiB available. Free space before testing.",need as f64/1073741824.,available as f64/1073741824.))}
    Ok(())
}
#[cfg(not(windows))]
fn check_space(_path:&Path,_need:u64)->Reply<()>{Ok(())}
fn report(path: &Path, report: &Value) -> Reply<()> {
    // Write a replacement beside the last complete report. Disk-full or
    // interruption must not truncate the previous valid checkpoint.
    let dir=path.parent().ok_or("Report path has no parent")?;
    let mut f=tempfile::NamedTempFile::new_in(dir).map_err(err)?;
    serde_json::to_writer(&mut f, report).map_err(err)?;
    f.flush().map_err(err)?;
    f.as_file().sync_all().map_err(err)?;
    f.persist(path).map_err(err)?;
    Ok(())
}
fn control(p: &Path, v: &str) -> Reply<()> {
    fs::write(p, v).map_err(err)
}
fn notify(app: &AppHandle, s: &str) {
    let _ = app.emit("void-launch-progress", s);
    let _ = app.emit("void-log", format!("[AutoBench] {s}"));
}
fn live(app: &AppHandle, label: &str, detail: &str, record: bool) {
    let message = format!("{label} — {detail}");
    let _ = app.emit("void-autobench-progress", json!({"message":message,"record":record}));
    if record { notify(app, &message); }
}
fn stop_child(state: &Launcher) -> Reply<()> {
    let mut child = state.child.lock().map_err(err)?;
    if let Some(p) = child.as_mut() {
        if p.try_wait().map_err(err)?.is_none() {
            p.kill().map_err(err)?;
        }
        p.wait().map_err(err)?;
    }
    *child = None;
    state.session.lock().map_err(err)?.take();
    Ok(())
}
fn child_running(state: &Launcher) -> Reply<bool> {
    let mut child = state.child.lock().map_err(err)?;
    match child.as_mut() {
        Some(p) => Ok(p.try_wait().map_err(err)?.is_none()),
        None => Ok(false),
    }
}
fn strip_ansi(line: &str) -> String {
    let mut out = String::new();
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if chars.next() == Some('[') {
                for d in chars.by_ref() {
                    if ('@'..='~').contains(&d) {
                        break;
                    }
                }
            }
        } else {
            out.push(c)
        }
    }
    out
}
#[derive(Clone, Copy, Debug)]
struct Sample {
    fps: f64,
    ms: f64,
    draws: u32,
    dropped: u32,
    pending: u32,
    busy: u32,
}
fn parse(line: &str) -> Option<Sample> {
    let clean = strip_ansi(line);
    let (head, rest) = clean.split_once(" fps, ")?;
    let fps = head.split_whitespace().last()?.parse::<f64>().ok()?;
    let (ms, _) = rest.split_once(" ms/frame")?;
    let ms = ms.parse::<f64>().ok()?;
    let (before, tail) = rest.split_once(" draws/frame; dropped per frame: ")?;
    let draws = before.split_whitespace().last()?.parse().ok()?;
    let (dropped, tail) = tail.split_once(" without a host pipeline (")?;
    let (pending, _) = tail.split_once(" being made)")?;
    let (_, busy) = tail.split_once("the card about ")?;
    let busy = busy.split('%').next()?.parse().ok()?;
    if !fps.is_finite() || !ms.is_finite() || fps <= 0. || ms <= 0. {
        return None;
    }
    Some(Sample {
        fps,
        ms,
        draws,
        dropped: dropped.parse().ok()?,
        pending: pending.parse().ok()?,
        busy,
    })
}
fn median(mut v: Vec<f64>) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(f64::total_cmp);
    let n = v.len();
    Some(if n % 2 == 0 {
        (v[n / 2 - 1] + v[n / 2]) / 2.
    } else {
        v[n / 2]
    })
}
fn stats(s: &[Sample]) -> Value {
    json!({"intervals":s.len(),"median_fps":median(s.iter().map(|x|x.fps).collect()),"median_ms":median(s.iter().map(|x|x.ms).collect()),"median_draws":median(s.iter().map(|x|x.draws as f64).collect()),"median_gpu_busy_pct":median(s.iter().map(|x|x.busy as f64).collect()),"dropped_intervals":s.iter().filter(|x|x.dropped>0||x.pending>0).count(),"samples":s.iter().map(|x|json!({"fps":x.fps,"ms":x.ms,"draws":x.draws,"dropped":x.dropped,"pending":x.pending,"busy":x.busy})).collect::<Vec<_>>()})
}
// Read only complete log lines; keep the partial tail for the next poll.
struct Tail {
    file: fs::File,
    partial: String,
}
impl Tail {
    fn new(p: &Path) -> Reply<Self> {
        Ok(Self {
            file: fs::File::open(p).map_err(err)?,
            partial: String::new(),
        })
    }
    fn read(&mut self) -> Reply<Vec<String>> {
        let mut b = Vec::new();
        self.file.read_to_end(&mut b).map_err(err)?;
        self.partial.push_str(&String::from_utf8_lossy(&b));
        let Some(i) = self.partial.rfind('\n') else {
            return Ok(Vec::new());
        };
        let left = self.partial.split_off(i + 1);
        let full = std::mem::replace(&mut self.partial, left);
        Ok(full.lines().map(str::to_owned).collect())
    }
}
fn capture(
    app: &AppHandle,
    state: &Launcher,
    run: &Run,
    seconds: u64,
    camera_seconds: u64,
    running_seconds: u64,
    diagnostic: bool,
    shader_candidate: bool,
    expect_async: bool,
    expect_v5: bool,
    canonical: &str,
    label: &str,
) -> Reply<Value> {
    let mut tail = Tail::new(&run.log)?;
    let boot = Instant::now();
    let mut last_stats = boot;
    let mut menu = false;
    let mut loading = false;
    let mut ready = 0;
    let mut hook = false;
    let mut run_requested: Option<Instant> = None;
    let mut last_input_mode = String::new();
    let mut phase_input_at: Option<Instant> = None;
    let mut last_live = boot;
    let mut last_draws = 0;
    let mut last_pending = 0;
    let mut moving_verified = false;
    let mut movement_at: Option<Instant> = None;
    let mut start: Option<Instant> = None;
    let mut sweep: Option<Instant> = None;
    let mut still: Option<Instant> = None;
    let mut running = Vec::new();
    let mut stationary = Vec::new();
    let mut rotating = Vec::new();
    let mut phase = "boot";
    let mut bad_scene = 0;
    let mut gpu_reports: Vec<Value> = Vec::new();
    let mut passes81 = 0u32;
    let mut shader_seen = false;
    let mut v70_active=false;
    let mut native71_count=0u64;
    let mut v70_metrics=Value::Null;
    let mut v72_metrics=Value::Null;
    let mut async_seen = false;
    let mut startup_ok = false;
    let mut stats79 = Value::Null;
    let mut own_queue80 = None;
    let mut tiles80 = [0u64; 5];
    let mut probe = [V78Stats::default();3];
    let mut v5_seen = false;
    let mut renderer = "";
    let mut compiler6=false;
    let mut compute_batches=0u64;
    let mut graph = Value::Null;
    let mut frame_graph = Value::Null;
    let mut plan62 = Value::Null;
    let mut first_plan = Value::Null;
    let mut first_graph = Value::Null;
    let mut rays66_loaded = false;
    let mut light66_loaded = false;
    let mut shader66_other_path = false;
    let mut cascade75_loaded=false;
    let mut cascade75_fallback=false;
    let mut regions68_loaded=false;
    let mut quality68=None;
    let mut hot67_loaded = false;
    let mut hot67_bound = false;
    let mut hot67_foliage_loaded=false;
    let mut hot67_foliage_bound=false;
    let mut hot67_fallback = false;
    let mut lighting65_loaded = false;
    let mut lighting65_other_path = false;
    let mut shadow62 = false;
    let mut shadow_fallback = false;
    let is62=super::render62::profile(canonical);
    let is63=super::render63::mode(canonical).is_some();
    let mut plan63=Value::Null;
    let mut first63=Value::Null;
    let mut progress_at = boot;
    let mut completed = 0u64;
    let mut frame_us: [Vec<u32>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    let mut gpu_samples: Vec<Value> = Vec::new();
    live(app,label,"Waiting for game / shaders",true);
    loop {
        if CANCEL.load(Ordering::Acquire) {
            return Err("Cancelled".into());
        }
        {
            let mut child = state.child.lock().map_err(err)?;
            match child.as_mut() {
                Some(p) => {
                    if let Some(status) = p.try_wait().map_err(err)? {
                        return Err(format!(
                            "Engine exited before benchmark completed: {status}"
                        ));
                    }
                }
                None => return Err("Engine process missing before benchmark completed".into()),
            }
        }
        for line in tail.read()? {
            if let Some((_, mode)) = strip_ansi(&line).split_once("VOID AutoBench input mode=") {
                last_input_mode = mode.trim().to_owned();
                live(app,label,&format!("Game input acknowledged: {last_input_mode}"),true);
            }
            if let Some((_, raw)) = strip_ansi(&line).split_once("VOID AutoBench movement speed=") {
                if raw.trim().parse::<f32>().ok().is_some_and(|v| v.is_finite() && v > 0.5) {
                    movement_at = Some(Instant::now());
                    if run_requested.is_some() && start.is_none() && last_input_mode == "run-circle" {
                        start = Some(Instant::now());
                        moving_verified = true;
                        phase = "run-circle";
                        live(app,label,&format!("Phase 1/3: running in a circle ({running_seconds}s) — player movement verified"),true);
                    }
                }
            }
            if line.contains("os error 112") || line.contains("There is not enough space on the disk") {
                return Err("AutoBench stopped: disk space exhausted. Previous report is preserved.".into())
            }
            if line.contains("VOID71 native RT selected") {native71_count+=1;}
            if let Some((_,fields))=line.split_once("VOID72_74 ") {
                v72_metrics=super::render51::fields(&strip_ansi(fields));
            }

            if line.contains("VOID70 startup compiler=paired_integer") {v70_active=true;}
            if let Some((_,fields))=line.split_once("VOID70 active=") {
                v70_metrics=super::render51::fields(&format!("active={}",strip_ansi(fields)));
            }
            if line.contains("VOID6 renderer: v6"){renderer="v6";}
            if line.contains("VOID5 compiler backend: integer-dag6"){compiler6=true;}
            if let Some((_,fields))=line.split_once("VOID61_GRAPH "){
                frame_graph=super::render51::fields(&strip_ansi(fields));
                if (is62||is63) && start.is_some() && first_graph.is_null(){first_graph=frame_graph.clone();}
            }
            if let Some((_,fields))=line.split_once("VOID63 "){
                plan63=super::render51::fields(&strip_ansi(fields));
                if start.is_some() && first63.is_null(){first63=plan63.clone();}
            }
            if let Some((_,fields))=line.split_once("VOID62_PLAN "){
                plan62=super::render51::fields(&strip_ansi(fields));
                if start.is_some() && first_plan.is_null(){first_plan=plan62.clone();}
            }
            if line.contains("DLSS: feature made") {
                let s=strip_ansi(&line);
                let exact=["render=1712x960","output=2560x1440","perf_quality=2","preset=\"L\""].iter().all(|token|s.split_whitespace().any(|v|v==*token));
                quality68=Some(quality68.unwrap_or(true)&&exact);
            }
            if matches!(canonical,"V75"|"V76") {
                if line.contains("shader replaced") && line.contains("191ecaed66eea3b1") {
                    let normalized=strip_ansi(&line).to_lowercase().replace('\\',"/");
                    let candidate=normalized.contains(if canonical=="V76" {"/void76/"} else {"/void75/"}) && !normalized.contains("/nvidia-od/");
                    cascade75_loaded |= candidate;
                    cascade75_fallback |= !candidate;
                }
                cascade75_fallback |= line.contains("VOID67 shadow_bound=0");
            }
            if matches!(canonical,"V68"|"V68P") && line.contains("shader replaced") && line.contains("191ecaed66eea3b1"){
                let path=strip_ansi(&line).to_lowercase().replace('\\',"/");
                regions68_loaded |= path.contains("/void68/") && !path.contains("/nvidia-od/");
                hot67_fallback |= !path.contains("/void68/") || path.contains("/nvidia-od/");
            }
            if line.contains("VOID67 shadow_bound=1"){hot67_bound=true;}
            if line.contains("VOID67 shadow_bound=0")||line.contains("VOID67 foliage_bound=0"){hot67_fallback=true;}
            if line.contains("VOID67 foliage_bound=1"){hot67_foliage_bound=true;}
            if matches!(canonical,"V67"|"V67P") && line.contains("shader replaced") && line.contains("d9fcb8a4425fc59b") { let normalized=strip_ansi(&line).to_lowercase().replace('\\',"/"); hot67_foliage_loaded |= normalized.contains("/void67/"); }
            if matches!(canonical,"V67"|"V67P") && line.contains("shader replaced") && line.contains("191ecaed66eea3b1") { let normalized=strip_ansi(&line).to_lowercase().replace('\\',"/"); hot67_loaded |= normalized.contains("/void67/") && !normalized.contains("/nvidia-od/"); }
            if matches!(canonical,"V66"|"V66P") && line.contains("shader replaced"){
                let ray = ["002e93a6cc2aa355","07c93bfb77fecebb","0e64f14fae060d04","96ccb14ef981fd85","dbdbf36298727135"].iter().any(|h|line.contains(*h));
                let light = line.contains("1cd9bc634417a981") || line.contains("78a7a69c077ecfdc");
                if ray || light {
                    let path=strip_ansi(&line).to_lowercase().replace('\\',"/");
                    if path.contains("/void66/") && !path.contains("/nvidia-od/") {
                        rays66_loaded |= ray;
                        light66_loaded |= light;
                    } else { shader66_other_path = true; }
                }
            }
            if matches!(canonical,"V65L"|"V65LP"|"V68"|"V68P"|"V67"|"V67P") && line.contains("shader replaced") && (line.contains("1cd9bc634417a981") || line.contains("78a7a69c077ecfdc")){
                let path=strip_ansi(&line).to_lowercase().replace('\\',"/");
                if ((matches!(canonical,"V68"|"V68P") && path.contains("/void68/")) || (!matches!(canonical,"V68"|"V68P") && path.contains("/void65/")) || (matches!(canonical,"V67"|"V67P") && path.contains("/void67/"))) && !path.contains("/nvidia-od/"){lighting65_loaded=true;}else{lighting65_other_path=true;}
            }
            if super::render62::shadow(canonical) && line.contains("shader replaced") && line.contains("191ecaed66eea3b1"){
                let path=strip_ansi(&line).to_lowercase().replace('\\',"/");
                if path.contains("/void62/") && !path.contains("/nvidia-od/"){shadow62=true;}else{shadow_fallback=true;}
            }
            if let Some((_,fields))=line.split_once("VOID6_GRAPH "){
                graph=super::render51::fields(&strip_ansi(fields));
            }
            if line.contains("VOID_SCHEDULE_V1 ") && line.contains("queue=compute "){
                compute_batches=compute_batches.max(super::render51::fields(&strip_ansi(&line))["batches"].as_u64().unwrap_or(0));
            }
            if line.contains("VOID51 renderer: ay") {
                renderer = "ay";
            }
            if line.contains("VOID51 renderer: stock") {
                renderer = "stock";
            }
            if let Some((_, fields)) = line.split_once("VOID51_GRAPH ") {
                graph = super::render51::fields(&strip_ansi(fields));
            }
            if start.is_none()
                && let Some((_, stats)) = line.split_once("VOID shader/pipeline cache ")
            {
                let cache = super::render51::fields(&strip_ansi(stats));
                let n = cache["made"]
                    .as_u64()
                    .unwrap_or(0)
                    .saturating_add(cache["loaded"].as_u64().unwrap_or(0));
                if n > completed {
                    completed = n;
                    progress_at = Instant::now();
                }
            }
            if line.contains("VOID5 compiler backend: region-dag") {
                v5_seen = true;
            }
            if line.contains("VOID AutoBench input active") {
                hook = true;
            }
            if let Some((_,fields))=line.split_once("VOID80_QUEUE ") {
                own_queue80=super::render51::fields(&strip_ansi(fields))["own_queue"].as_u64();
            }
            if let Some((_,fields))=line.split_once("VOID80_TILES ") {
                let v=super::render51::fields(&strip_ansi(fields));
                for (sum,key) in tiles80.iter_mut().zip(["frames","calls","mapped","unmapped","sends"]) {
                    *sum+=v[key].as_u64().unwrap_or(0);
                }
            }
            if run.shader79 != 0 && let Some((_,fields))=line.split_once("VOID79_STATS ") {
                stats79=super::render51::fields(&strip_ansi(fields));
            }
            if line.contains("VOID async lab: verified title startup instructions") {
                let clean = strip_ansi(&line);
                let workers = if run.async_mode=="8-off" { "workers=8" } else { "workers=5" };
                startup_ok = clean.contains(workers) && clean.contains(if expect_async {"async_compute=true"} else {"async_compute=false"});
            }
            if expect_async
                && line.contains("VOID async lab: verified title startup instructions")
                && strip_ansi(&line).contains("async_compute=true")
            {
                async_seen = true;
            }
            // Attribute complete present-return windows to phases, avoiding transitions.
            let w = if let Some(t) = still {
                Some((2, t))
            } else if let Some(t) = sweep {
                Some((1, t))
            } else {
                start.map(|t| (0, t))
            };
            if let Some((i, t)) = w {
                let limit = [running_seconds,camera_seconds,seconds][i];
                if t.elapsed() >= Duration::from_secs(8) && t.elapsed() < Duration::from_secs(limit) {
                    if run.fence_mode != "off" && line.contains("VOID78_") {
                        probe[i].observe(&strip_ansi(&line),run.fence_mode)?;
                    }
                    if let Some((_, raw)) = strip_ansi(&line).split_once("VOID_FRAME_US ") {
                        if let Ok(v) = serde_json::from_str::<Vec<u32>>(raw.trim()) {
                            frame_us[i].extend(v.into_iter().filter(|&x| x > 0));
                        }
                    }
                    if let Some((_, csv)) = line.split_once(" csv=") {
                        if line.starts_with("[VOID_GPU]") {
                            let p: Vec<_> = csv.split(',').map(str::trim).collect();
                            if p.len() >= 11 {
                                let n =
                                    |j: usize| p[j].parse::<f64>().ok().filter(|x| x.is_finite());
                                gpu_samples.push(json!({"phase":(["running","camera","stationary"][i]),"gpu":(p[2]),"uuid":(p[1]),"temp_c":n(3),"graphics_mhz":n(4),"memory_mhz":n(5),"util_pct":n(6),"vram_used_mib":n(7),"vram_total_mib":n(8),"power_w":n(9),"pstate":(p[10])}));
                            }
                        }
                    }
                }
            }
            if shader_candidate
                && line.contains("shader replaced")
                && line.contains("191ecaed66eea3b1")
                && line.contains("shadow-exact-combo-v3")
            {
                shader_seen = true;
            }
            // First-chance exceptions and recoverable driver warnings are not terminal.
            // Process exit and telemetry/startup watchdogs determine failure instead.
            if line.contains("VOID81_TOTAL ") {
                passes81 += 1;
            }
            if diagnostic && line.contains("(LARP_CARD_TIMES)") {
                let window = if let Some(t) = still {
                    Some(("stationary", t))
                } else if let Some(t) = sweep {
                    Some(("camera", t))
                } else {
                    start.map(|t| ("running", t))
                };
                if let Some((phase, t)) = window {
                    if t.elapsed() >= Duration::from_secs(10) && gpu_reports.len() < 1024 {
                        gpu_reports.push(json!({"phase":phase,"phase_elapsed_ms":t.elapsed().as_millis() as u64,"line":strip_ansi(&line)}));
                    }
                }
            }
            let Some(s) = parse(&line) else { continue };
            last_stats = Instant::now();
            last_draws = s.draws;
            last_pending = s.pending;
            if start.is_none() {
                if !hook {
                    continue;
                }
                if !loading && s.draws >= 5 && s.draws < 50 && !menu {
                    control(&run.control, "menu")?;
                    menu = true;
                    phase = "menu";
                    live(app,label,"Main menu detected — sending Continue",true);
                }
                if s.draws >= 1000 {
                    if !loading {
                        control(&run.control, "idle")?;
                        loading = true;
                        phase = "loading";
                        live(app,label,"3D scene detected — waiting for stable gameplay",true);
                    }
                }
                if loading && s.draws >= 3000 && s.dropped == 0 && s.pending == 0
                {
                    ready += 1;
                } else {
                    ready = 0;
                }
                if ready >= 2 && run_requested.is_none() {
                    control(&run.control.with_extension("environment"), "lock")?;
                    live(app,label,"Setting noon and CLEAR using App Maker",true);
                    control(&run.control, "run-circle")?;
                    run_requested = Some(Instant::now());
                    phase_input_at = run_requested;
                    phase = "movement-check";
                    live(app,label,"Checking movement input before phase 1/3",true);
                }
            } else {
                if s.draws < 1000 {
                    bad_scene += 1;
                    if bad_scene >= 3 {
                        return Err("Scene left 3D gameplay during capture".into());
                    }
                    continue;
                } else {
                    bad_scene = 0;
                }
                // First interval after phase transition overlaps the previous phase; discard it.
                if let Some(t) = still {
                    if t.elapsed() >= Duration::from_secs(6) {
                        stationary.push(s);
                    }
                } else if let Some(t) = sweep {
                    if t.elapsed() >= Duration::from_secs(6) {
                        rotating.push(s);
                    }
                } else if start.is_some_and(|t| t.elapsed() >= Duration::from_secs(6)) {
                    running.push(s);
                }
            }
        }
        if run_requested.is_some_and(|t| t.elapsed() > Duration::from_secs(25)) && start.is_none() {
            return Err("AutoBench movement not verified: player did not respond to running input".into());
        }
        if phase_input_at.is_some_and(|t| t.elapsed() > Duration::from_secs(8)) {
            let wanted = if still.is_some() {"idle"} else if sweep.is_some() {"camera"} else {"run-circle"};
            if last_input_mode != wanted { return Err(format!("AutoBench input mode {wanted} not acknowledged")); }
            phase_input_at = None;
        }
        if start.is_some() && sweep.is_none() && movement_at.is_some_and(|t| t.elapsed() > Duration::from_secs(20)) {
            return Err("AutoBench movement stopped during running phase".into());
        }
        if last_live.elapsed() >= Duration::from_secs(1) {
            last_live = Instant::now();
            let detail = if let Some(t) = still {
                format!("Phase 3/3: stationary — {} / {seconds}s",t.elapsed().as_secs().min(seconds))
            } else if let Some(t) = sweep {
                format!("Phase 2/3: camera sweep — {} / {camera_seconds}s",t.elapsed().as_secs().min(camera_seconds))
            } else if let Some(t) = start {
                format!("Phase 1/3: running — {} / {running_seconds}s",t.elapsed().as_secs().min(running_seconds))
            } else if run_requested.is_some() {
                format!("Waiting for movement confirmation — input {last_input_mode}")
            } else {
                format!("{phase} — {last_draws} draws/frame, {last_pending} pipelines pending; {}s elapsed",boot.elapsed().as_secs())
            };
            live(app,label,&detail,false);
        }
        if !hook && boot.elapsed() > Duration::from_secs(90) {
            return Err("Native AutoBench input hook not detected; rebuild engine".into());
        }
        if start.is_none()
            && boot.elapsed() > Duration::from_secs(600)
            && (progress_at.elapsed() > Duration::from_secs(120)
                || boot.elapsed() > Duration::from_secs(1800))
        {
            return Err(format!(
                "Startup timeout in {phase}. {completed} pipelines ready. Last progress {}s ago.",
                progress_at.elapsed().as_secs()
            ));
        }
        if start.is_some() && last_stats.elapsed() > Duration::from_secs(35) {
            return Err("No frame telemetry for 35 seconds; possible hang".into());
        }
        if let Some(t) = start {
            if let Some(x) = still {
                if x.elapsed() >= Duration::from_secs(seconds) {
                    break;
                }
            } else if let Some(x) = sweep {
                if x.elapsed() >= Duration::from_secs(camera_seconds) {
                    control(&run.control, "idle")?;
                    still = Some(Instant::now());
                    phase_input_at = still;
                    phase = "stationary";
                    live(app,label,&format!("Phase 3/3: standing still ({seconds}s)"),true);
                }
            } else if t.elapsed() >= Duration::from_secs(running_seconds) {
                control(&run.control, "camera")?;
                sweep = Some(Instant::now());
                phase_input_at = sweep;
                phase = "camera";
                live(app,label,&format!("Phase 2/3: circular camera sweep ({camera_seconds}s)"),true);
            }
        }
        thread::sleep(Duration::from_millis(400));
    }
    control(&run.control, "idle")?;
    live(app,label,"Validating and saving measured results",true);
    if canonical=="V77" {
        if passes81==0 {
            return Err("V77 logged no VOID81_TOTAL line. The engine was not rebuilt from this source.".into());
        }
        for phase in ["running", "camera", "stationary"] {
            if !gpu_reports.iter().any(|row| row["phase"] == phase &&
                row["line"].as_str().is_some_and(|s| s.contains("VOID77 MRT6 (LARP_CARD_TIMES)") && s.contains(" missing_layouts=0 pixel_groups_ms=ps=") && s.contains(" rt["))) {
                return Err(format!("V77 missing complete six-target GPU timings or layouts during {phase}. Check the engine build and session log."));
            }
        }
    }
    let queue_times=super::render51::queue_times(&gpu_reports);
    if matches!(canonical,"TP"|"V6SP"|"V61P"|"V61AP"|"V62P"|"V62AP"|"V62HP"|"V63D"|"V63AD"|"V65LP"|"V66P"|"V67P"|"V68P"|"V69P")
        && ["running","camera","stationary"].iter().any(|p|queue_times[*p].is_null()){
        return Err("No complete GPU timing windows in one or more phases. Inspect the session log.".into());
    }
    if is63 {
        if plan63["mode"]!=json!(super::render63::mode(canonical).unwrap()) || first63.is_null(){
            return Err(format!("Missing 6.3 engine evidence: {plan63}"));
        }
        if matches!(canonical,"V69"|"V69P") {
            if plan63["original_queues"]!=1 || !super::render63::original_queues(&frame_graph) {
                return Err(format!("Invalid 6.9.2 queue routing: {frame_graph}"));
            }
        } else if super::render63::adaptive(canonical) {
            if !super::render51::valid61(&frame_graph,true){
                return Err(format!("Invalid 6.3 adaptive graph: {frame_graph}"));
            }
        } else if !frame_graph.is_null(){return Err("Unexpected graph in serial 6.3 experiment".into());}
    } else if !plan63.is_null(){return Err("Unexpected 6.3 experiment in control".into());}
    if is62 {
        if plan62["adaptive"]!=u8::from(super::render62::adaptive(canonical)) || first_plan.is_null(){
            return Err(format!("Missing 6.2 engine evidence for {canonical}: {plan62}"));
        }
        if super::render62::adaptive(canonical){
            if !super::render51::valid61(&frame_graph,true){
                return Err(format!("Invalid adaptive graph or capacity exceeded: {frame_graph}"));
            }
        } else if !frame_graph.is_null(){return Err("Unexpected queue graph in serial profile".into());}
        if super::render62::shadow(canonical) && (!shadow62 || shadow_fallback || plan62["shadow_fallback"]!=0 || plan62["shadow_bound"].as_u64().unwrap_or(0)==0){
            return Err("V62H shadow replacement not verified or driver fallback active".into());
        }
    } else if !plan62.is_null(){return Err("Unexpected 6.2 optimization in control".into());}
    else if matches!(canonical,"V61"|"V61A"|"V61P"|"V61AP") {
        if !super::render51::valid61(&frame_graph,matches!(canonical,"V61A"|"V61AP")){
            return Err(format!("Missing or invalid 6.1 queue evidence ({canonical}): {frame_graph}"));
        }
    } else if !is63 && !frame_graph.is_null() {
        return Err("Unexpected frame graph active in a control profile".into());
    }
    if is62 || (is63 && !matches!(canonical,"V64N"|"V64S"|"V65L"|"V65LP"|"V68"|"V68P"|"V66"|"V66P"|"V67"|"V67P")) || matches!(canonical,"V6"|"V6S"|"V6P"|"V6SP"|"V61"|"V61A"|"V61P"|"V61AP"|"V62P"|"V62AP"|"V62HP") {
        if graph.is_object(){graph["compute_batches"]=json!(compute_batches);graph["compiler6"]=json!(compiler6);}
        if renderer!="v6" || !super::render51::valid6(&graph,matches!(canonical,"V6"|"V6P")){
            return Err(format!("Incomplete VOID 6 evidence. Renderer {renderer}, counters {graph}"))
        }
    }
    if canonical == "AY" && (renderer != "ay" || !super::render51::evidence(&graph)) {
        return Err(format!(
            "Incomplete AY renderer evidence. Renderer {renderer}, counters {graph}"
        ));
    }
    if matches!(canonical,"T"|"TP"|"V64N"|"V64S"|"V65L"|"V65LP"|"V68"|"V68P"|"V66"|"V66P"|"V67"|"V67P") && renderer != "stock" {
        return Err("Stock renderer startup marker missing".into());
    }
    if expect_v5 && !v5_seen {
        return Err("VOID5 backend startup marker not observed".into());
    }
    if matches!(canonical,"V75"|"V76") && (renderer!="stock" || !cascade75_loaded || !hot67_bound || cascade75_fallback) {
        return Err(format!("{canonical} cascade not verified: loaded={cascade75_loaded} bound={hot67_bound} fallback={cascade75_fallback}"));
    }
    if matches!(canonical,"V72"|"V73"|"V74") {
        let pressure=if matches!(canonical,"V72"|"V74"){1u64}else{0};
        let traversal=if matches!(canonical,"V73"|"V74"){1u64}else{0};
        if renderer!="stock" || v72_metrics["pressure"].as_u64()!=Some(pressure)
            || v72_metrics["traversal"].as_u64()!=Some(traversal)
            || (traversal==1 && v72_metrics["tlas_requests"].as_u64().unwrap_or(0)==0) {
            return Err(format!("V72–V74 experiment not observed in engine telemetry: {v72_metrics}"));
        }
        // Warm translations may legitimately have zero rewrites in this run.
    }
    if canonical=="V71" && native71_count==0 {return Err("No guarded native RT shader selected; V71 experiment did not activate".into());}
    if canonical=="V71" && (!v70_active || v70_metrics["active"]!=1 || renderer!="stock") {
        return Err("Missing VOID 7 startup or runtime counters".into());
    }
    if run.tiles80 && (!startup_ok || own_queue80!=Some(u64::from(run.tile_queue)) || tiles80[0]==0) {
        return Err(format!("V80 needs a native NVIDIA adapter, 8 workers, async off and the requested tile queue. Got own_queue={own_queue80:?} tiles={tiles80:?}"));
    }
    let stats80=json!({"own_queue":own_queue80,"frames":tiles80[0],"calls":tiles80[1],"mapped":tiles80[2],
        "unmapped":tiles80[3],"sends":tiles80[4],"calls_per_frame":tiles80[1] as f64/tiles80[0].max(1) as f64});
    if run.shader79!=0 {
        if !startup_ok || stats79["mode"].as_u64()!=Some(u64::from(run.shader79))
            || stats79["nvidia"].as_u64()!=Some(1) || stats79["reads"].as_u64().unwrap_or(0)==0 {
            return Err(format!("V79 needs an NVIDIA adapter, 8 workers, async off and matching cached shader evidence. Got {stats79}"));
        }
        let loads=stats79["loads"].as_u64().unwrap_or(0);
        let values=stats79["values"].as_u64().unwrap_or(0);
        if (loads>0)!=(run.shader79 & 1 != 0) || (values>0)!=(run.shader79 & 2 != 0) {
            return Err(format!("V79 requested shader changes were not observed. Got {stats79}"));
        }
        stats79["workers"]=json!(8);
        stats79["async_compute"]=json!(false);
    }
    let mut evidence = Value::Null;
    if run.fence_mode != "off" {
        if !startup_ok { return Err("V78 worker or async setting unverified".into()); }
        let mut active = true;
        for (name, stats) in ["running","camera","stationary"].into_iter().zip(probe) {
            if stats.frames == 0.0 || (run.gpu_timing && stats.gpu_frames == 0.0) {
                return Err(format!("V78 missing timing evidence during {name}. Check the build and engine log."));
            }
            let valid = stats.uploads > 0 && (!expect_async || stats.compute > 0)
                && if run.fence_mode=="combined" { stats.splits==0 } else { stats.splits>0 };
            active &= valid;
            evidence[name] = stats.summary(valid);
        }
        evidence["active"] = json!(active);
        evidence["mode"] = json!(run.fence_mode);
        evidence["workers"] = json!(if run.async_mode=="8-off"{8}else{5});
    }
    if expect_async && !async_seen {
        return Err("Requested native async startup was not observed; refusing FPS ranking".into());
    }
    if shader_candidate && !shader_seen {
        return Err("Shadow candidate replacement not observed; refusing FPS ranking".into());
    }
    if stationary.len() < 3 {
        return Err("Too few stationary samples; benchmark invalid".into());
    }
    if rotating.len() < 3 || running.len() < 3 {
        return Err("Too few camera or running samples; benchmark invalid".into());
    }
    let combined: Vec<_> = running
        .iter()
        .chain(rotating.iter())
        .chain(stationary.iter())
        .copied()
        .collect();
    let per_frame = |v: &[u32]| -> Value {
        if v.is_empty() {
            return Value::Null;
        }
        let mut s = v.to_vec();
        s.sort_unstable();
        let q = |p: f64| s[((s.len() - 1) as f64 * p).round() as usize] as f64 / 1000.;
        let n = ((s.len() as f64 * 0.01).ceil() as usize).max(1);
        let tail = s[s.len() - n..].iter().map(|&x| x as f64).sum::<f64>() / n as f64 / 1000.;
        json!({"frames":s.len(),"median_ms":q(0.5),"p95_ms":q(0.95),"p99_ms":q(0.99),"max_ms":q(1.),"slowest_1pct_mean_ms":tail,"one_pct_low_fps":1000./tail,"samples_us":v})
    };
    let all_frames: Vec<u32> = frame_us.iter().flatten().copied().collect();
    Ok(
        json!({"v80":stats80,"v79":stats79,"v78":evidence,"environment":{"time_requested":"12:00:00","weather_requested":"CLEAR","frozen_and_dry":null,"direct_weather_hash_readback":false,"movement_verified":moving_verified,"verified_through_capture":false},"renderer":renderer,"void70":v70_metrics,"void75":{"loaded":canonical=="V75" && cascade75_loaded,"bound":canonical=="V75" && hot67_bound,"fallback":canonical=="V75" && cascade75_fallback},"void76":{"loaded":canonical=="V76" && cascade75_loaded,"bound":canonical=="V76" && hot67_bound,"fallback":canonical=="V76" && cascade75_fallback},"void72_74":v72_metrics,"native71_selected":native71_count,"graph":graph,"frame_graph":frame_graph,"shaders66_loaded":rays66_loaded&&light66_loaded&&!shader66_other_path,"dlss_quality68":quality68,"regions68_loaded":regions68_loaded&&hot67_bound&&!hot67_fallback,"hot67_loaded":hot67_loaded&&hot67_bound&&hot67_foliage_loaded&&hot67_foliage_bound&&!hot67_fallback,"hot67_foliage_bound":hot67_foliage_bound,"hot67_bound":hot67_bound,"hot67_fallback":hot67_fallback,"lighting65_loaded":lighting65_loaded&&!lighting65_other_path,"plan63":plan63,"activity63":super::render63::delta(&first63,&plan63),"plan62":plan62,"activity62":super::render62::delta(&first_plan,&plan62),"routing62":super::render62::delta(&first_graph,&frame_graph),"shadow62":shadow62&&!shadow_fallback,"present_intervals":{"running":per_frame(&frame_us[0]),"camera":per_frame(&frame_us[1]),"stationary":per_frame(&frame_us[2]),"combined":per_frame(&all_frames),"note":"title present-return intervals, not display scan-out; phase edges excluded"},"gpu_samples":gpu_samples,"running":stats(&running),"stationary":stats(&stationary),"camera":stats(&rotating),"combined":stats(&combined),"readiness":"heuristic, not verified save or scene identity","gpu_timing":if diagnostic{json!({"diagnostic_only":true,"queues_by_phase":queue_times,"draws_by_last_stage_ms_lower_bound":super::render62::last_stage68(&gpu_reports),"hotspots":super::render62::hotspots(&gpu_reports),"reports":gpu_reports,"phase_attribution":"log receipt time; excludes first 10 seconds of each phase; GPU completion lag possible"})}else{Value::Null}}),
    )
}
#[tauri::command]
pub(super) fn autobench_cancel() -> Reply<()> {
    CANCEL.store(true, Ordering::Release);
    Ok(())
}
/// The result of a PLAY run in one line: the median FPS of each phase.
fn play_line(v:&Value)->String {
    let fps=|phase:&str|v[phase]["median_fps"].as_f64().map_or("?".to_owned(),|n|format!("{n:.1}"));
    format!("Play settings: {} FPS running, {} camera, {} standing, {} overall",fps("running"),fps("camera"),fps("stationary"),fps("combined"))
}

#[tauri::command]
pub(super) async fn autobench_start(
    app: AppHandle,
    config: Config,
    codes: Vec<String>,
    seconds: u64,
    camera_seconds: u64,
    running_seconds: u64,
    play_experimental: bool,
) -> Reply<String> {
    tauri::async_runtime::spawn_blocking(move||{
  if ACTIVE.compare_exchange(false,true,Ordering::AcqRel,Ordering::Acquire).is_err(){return Err("AutoBench is already running".into())}let _guard=Guard;CANCEL.store(false,Ordering::Release);
  let state=app.state::<Launcher>();let profiles=defaults()?;
  if codes.is_empty()||codes.len()>52||codes.iter().any(|c|paired(c).is_none())||!(20..=300).contains(&seconds)||!(20..=300).contains(&camera_seconds)||!(20..=300).contains(&running_seconds){return Err("Invalid variant list or duration".into())}
  updater::no_running()?;if child_running(&state)?{return Err("Stop the game first".into())}
  // All legs use the known Forge J configuration; user Play preferences are not overwritten.
  // PLAY alone keeps them: it measures what the Play button starts, on a copy of the save.
  let play_config=config.clone();
  let mut config=config;config.profile="series-x".into();for(k,v)in [("VOID_SHADER_MODEL","6.10"),("LARP_RESOLUTION","2560x1440"),("LARP_UPSCALER","dlss"),("LARP_UPSCALER_SCALE","quality"),("LARP_DLSS_PRESET","L"),("LARP_FRAME_GENERATOR","off"),("LARP_FRAME_GENERATION","off"),("LARP_MFG_UNLOCKER","0"),("LARP_FRAME_RATE","unlimited"),("LARP_DISPLAY_MODE","borderless"),("LARP_SKIP_INTRO","1"),("VOID_PIPELINE_STARTUP","full"),("LARP_GPU_DETILE","0"),("LARP_HEAP_AHEAD","0"),("LARP_INPLACE","0"),("LARP_RAM_PRIORITY","0"),("LARP_RECOMP","0"),("LARP_PRELOAD_THREADS","auto"),("LARP_FG_BACKEND","streamline"),("LARP_SUBRENDER_WORKERS","5"),("LARP_REFLEX_SLEEP","0")]{config.values.insert(k.into(),v.into());}for v in config.optional.values_mut(){*v=false;}
  let saves=state.data.join("7952987A").join("saves");if !saves.is_dir()||fs::read_dir(&saves).map_err(err)?.next().is_none(){return Err("Existing local saves are required for AutoBench".into())}
  let snapshot_bytes=tree_bytes(&state.data)?;const HEADROOM:u64=4*1024*1024*1024;check_space(&state.root,snapshot_bytes.saturating_mul(2).saturating_add(HEADROOM))?;
  let id=SystemTime::now().duration_since(UNIX_EPOCH).map_err(err)?.as_millis();let out=state.root.join("forge").join("autobench").join(format!("{id}-{}",std::process::id()));fs::create_dir_all(&out).map_err(err)?;
  let temp=tempfile::Builder::new().prefix("void-autobench-").tempdir_in(&state.root).map_err(err)?;let snapshot=temp.path().join("snapshot");copy_tree(&state.data,&snapshot)?;
  let path=out.join("report.json");let mut results=Vec::new();
  let mut summary=json!({"schema":2,"environment_target":{"time":"12:00:00","weather":"CLEAR","persistence":true},"workload":"isolated auto-continue; run-circle, camera-circle, stationary","running_seconds":running_seconds,"suite":if codes.iter().any(|k|k.starts_with("V79")) {"shader-schedule-79"} else {"paired-async"},"settings":config,"play_settings":play_config,"requested":codes,"stationary_seconds":seconds,"camera_seconds":camera_seconds,"runs":[],"complete":false});report(&path,&summary)?;
  for(i,code)in codes.iter().enumerate(){if CANCEL.load(Ordering::Acquire){break}check_space(&state.root,snapshot_bytes.saturating_add(HEADROOM))?;let label=format!("Test {}/{}: {code}",i+1,codes.len());live(&app,&label,"Copying isolated save and launching engine",true);let leg=temp.path().join(format!("run-{i}"));let log=out.join(format!("{:02}-{code}.log",i+1));fs::create_dir_all(&leg).map_err(err)?;let (source,async_mode)=paired(code).ok_or("Unknown paired profile")?;
   let canonical=source.to_owned();
   let play=code=="PLAY";
   let selected=if play {None} else {Some(profiles.get(source).ok_or_else(||format!("Missing Forge profile {source}"))?.clone())};
   let fence_mode = match code.as_str() {
       "V78" | "V78Q" => "adaptive",
       "V78B" => "forced",
       "V78C" | "V78D" | "V78P" => "combined",
       _ => "off",
   };
   let gpu_timing = matches!(code.as_str(),"V78P"|"V78Q");
   let shader79=match code.as_str() {"V79L"=>1,"V79R"=>2,"V79"=>3,"V79C"=>4,_=>0};
   let tiles80=matches!(code.as_str(),"V80"|"V80C");
   let run=Run{play,tile_queue:code.as_str()=="V80",tiles80,shader79,fence_mode,gpu_timing,async_mode,data:leg.join("data"),control:leg.join("input.txt"),log:log.clone(),launch_ini:leg.join("launch.ini"),controls_ini:leg.join("controls.ini")};copy_tree(&snapshot,&run.data)?;control(&run.control,"idle")?;if state.root.join("controls.ini").is_file(){fs::copy(state.root.join("controls.ini"),&run.controls_ini).map_err(err)?;}
   let diagnostic=gpu_timing || matches!(canonical.as_str(),"V77"|"AI"|"AJ"|"AW"|"V6P"|"TP"|"V6SP"|"V61P"|"V61AP"|"V62P"|"V62AP"|"V62HP"|"V63D"|"V63AD"|"V65LP"|"V66P"|"V67P"|"V68P"|"V69P");
   let mode=if play {play_experimental.then(||"play70".to_owned())} else {selected};
   let outcome=launch_inner(app.clone(),&state,if play {play_config.clone()} else {config.clone()},Some(!play),mode,Some("stock".into()),Some(false),Some(&run)).and_then(|_|capture(&app,&state,&run,seconds,camera_seconds,running_seconds,diagnostic,false,async_mode=="5-on",false,&canonical,&label));
   // Do not delete the private save copy until the process has actually exited.
   if let Err(e)=stop_child(&state){let retained=temp.keep();return Err(format!("Failed to stop benchmark engine: {e}. Isolated data retained at {}",retained.display()))}
   if let Ok(v)=&outcome && play {live(&app,&label,&play_line(v),true);}
   match &outcome {Ok(_)=>live(&app,&label,"Completed",true),Err(e)=>live(&app,&label,&format!("Failed: {e}"),true)};
   let fatal_setup=outcome.as_ref().err().is_some_and(|e|e.contains("AutoBench movement")||e.contains("AutoBench input mode")||e.contains("hook not detected")||e.contains("Startup timeout")||e.contains("runtime dependencies")||e.contains("Runtime dependencies")||e.contains("disk space exhausted"));
   let result=match outcome{Ok(v)=>json!({"rank_exclusion":if v["v78"]["active"]==false { Some("V78 inactive in one or more phases") } else { None },"variant":code,"async_requested":async_mode,"canonical":canonical,"log":log,"status":"completed","diagnostic_only":diagnostic || v["v78"]["active"]==false,"measurement":v}),Err(e)=>json!({"variant":code,"async_requested":async_mode,"canonical":canonical,"log":log,"status":"failed","diagnostic_only":diagnostic,"error":e})};results.push(result);summary["runs"]=json!(results);fs::remove_dir_all(&leg).map_err(err)?;report(&path,&summary)?;if fatal_setup{notify(&app,"AutoBench stopped: startup, disk space or native input requires validation");break;}
  }
  summary["complete"]=json!(results.len()==codes.len()&&results.iter().all(|r|r["status"]=="completed")&&!CANCEL.load(Ordering::Acquire));let mut ranking:Vec<_>=results.iter().filter(|r|super::render62::rankable(r)).filter_map(|r|Some((r["variant"].as_str()?.to_owned(),r["measurement"]["stationary"]["median_fps"].as_f64()?))).collect();ranking.sort_by(|a,b|b.1.total_cmp(&a.1));summary["stationary_ranking_provisional"]=json!(ranking);let mut overall:Vec<_>=results.iter().filter(|r|super::render62::rankable(r)).filter_map(|r|Some((r["variant"].as_str()?.to_owned(),r["measurement"]["combined"]["median_fps"].as_f64()?))).collect();overall.sort_by(|a,b|b.1.total_cmp(&a.1));summary["combined_ranking_provisional"]=json!(overall);
  // Compare medians only after the engine has exited.
  let mut comparisons=Vec::new();
  for pair in b"ABCDEFGHIJKLMNOPQRSTUVWXYZ".chunks_exact(2) {
      let on=(pair[0] as char).to_string();
      let off=(pair[1] as char).to_string();
      let score=|key:&str|median(overall.iter().filter(|(k,_)|k==key).map(|(_,fps)|*fps).collect());
      if let (Some(x),Some(y))=(score(&on),score(&off)){
          if y>0.0 {comparisons.push(json!({"profile":paired(&on).unwrap().0,"on":on,"off":off,"on_fps":x,"off_fps":y,"async_gain_pct":100.0*(x/y-1.0)}));}
      }
  }
  summary["async_pairs"]=json!(comparisons);
  let mut fences = Vec::new();
  for (base,test) in [("V78C","V78"),("V78D","V78B")] {
      let score = |key:&str| median(overall.iter().filter(|(k,_)| k==key).map(|(_,fps)|*fps).collect());
      if let (Some(x),Some(y)) = (score(base),score(test)) && x>0.0 {
          fences.push(json!({"control":base,"test":test,"control_fps":x,"test_fps":y,"gain_pct":100.0*(y/x-1.0)}));
      }
  }
  summary["v78_fence_pairs"]=json!(fences);
  let mut shader_pairs=Vec::new();
  let scores=|key:&str|overall.iter().filter(|(k,_)|k==key).map(|(_,fps)|*fps).collect::<Vec<f64>>();
  let controls=scores("V79C");
  if let Some(base)=median(controls.clone()) && base>0.0 {
      for name in ["V79L","V79R","V79"] {
          let candidate=scores(name);
          if let Some(fps)=median(candidate.clone()) {
              shader_pairs.push(json!({"control":"V79C","test":name,"control_fps":base,"test_fps":fps,
                  "gain_pct":100.0*(fps/base-1.0),"control_runs":controls.len(),"test_runs":candidate.len()}));
          }
      }
  }
  summary["v79_shader_pairs"]=json!(shader_pairs);
  let (controls,tests)=(scores("V80C"),scores("V80"));
  if let (Some(base),Some(fps))=(median(controls.clone()),median(tests.clone())) && base>0.0 {
      summary["v80_tile_pairs"]=json!([{"control":"V80C","test":"V80","control_fps":base,"test_fps":fps,
          "gain_pct":100.0*(fps/base-1.0),"control_runs":controls,"test_runs":tests}]);
  }
  report(&path,&summary)?;
  let passed=results.iter().filter(|r|r["status"]=="completed").count();
  let detail=format!("{} — {passed}/{} tests completed. Report saved.",if CANCEL.load(Ordering::Acquire){"Cancelled"}else if summary["complete"]==true{"Complete"}else{"Incomplete"},codes.len());
  live(&app,"AFK Queue",&detail,true);
  notify(&app,&format!("AutoBench report: {}",path.display()));Ok(path.to_string_lossy().into_owned())
 }).await.map_err(err)?
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_host_line() {
        let s=parse("\x1b[32m INFO\x1b[0m 24.5 fps, 40.8 ms/frame (1.2 ms preparing: copies), 5100 draws/frame; dropped per frame: 0 without a host pipeline (2 being made), 0 indirect executions; the card about 98% busy").unwrap();
        assert_eq!(s.draws, 5100);
        assert_eq!(s.pending, 2);
        assert_eq!(s.busy, 98);
    }
    #[test]
    fn mapping() {
        assert_eq!(mode("T").unwrap(), format!("{BASE}-opt-detile"));
        assert_eq!(paired("A"),Some(("T","5-on")));
        assert_eq!(paired("D"),Some(("V72","5-off")));
        assert_eq!(paired("V77"),Some(("V77","5-off")));
        assert_eq!(mode("V77").unwrap(),"void77");
    }
}


#[derive(Default, Clone, Copy)]
struct V78Stats {
    frames:f64, ms:f64, eligible:f64, gfx_wait:f64, compute_wait:f64,
    uploads:u64, splits:u64, compute:u64, waits:u64, mips:u64,
    gpu_frames:f64, gfx_ms:f64, compute_ms:f64, overlap:f64,
}
impl V78Stats {
    fn observe(&mut self,line:&str,mode:&str) -> Reply<()> {
        let gpu = line.contains("VOID78_GPU ");
        if !gpu && !line.contains("VOID78_QUEUE ") { return Ok(()); }
        let read = |key:&str| -> Reply<f64> {
            line.split_whitespace().filter_map(|x| x.split_once('=')).find(|(k,_)| *k==key)
                .and_then(|(_,v)| v.parse::<f64>().ok()).filter(|x| x.is_finite() && *x>=0.0)
                .ok_or_else(||format!("Invalid V78 field {key}"))
        };
        let f=read("frames")?;
        if gpu {
            self.gpu_frames+=f;
            self.gfx_ms+=f*read("graphics_ms")?;
            self.compute_ms+=f*read("compute_ms")?;
            self.overlap+=f*read("overlap_ms")?;
        } else {
            let expected = match mode {"combined"=>1,"adaptive"=>2,"forced"=>3,_=>0};
            if read("mode")? as i32 != expected {return Err("Unexpected V78 engine mode".into());}
            self.frames+=f;
            self.ms+=f*read("frame_ms")?;
            self.eligible+=f*read("eligible_ms")?;
            self.gfx_wait+=f*read("graphics_wait_ms")?;
            self.compute_wait+=f*read("compute_wait_ms")?;
            self.uploads+=read("uploads")? as u64;
            self.splits+=read("splits")? as u64;
            self.compute+=read("compute_batches")? as u64;
            self.waits+=read("upload_waits")? as u64;
            self.mips+=read("mip_updates")? as u64;
        }
        Ok(())
    }
    fn summary(&self,active:bool) -> Value {
        let mut v=json!({"active":active,"frames":self.frames,"upload_batches":self.uploads,
            "splits":self.splits,"compute_batches":self.compute,"upload_waits":self.waits,
            "mip_updates":self.mips,"eligible_ms_per_frame":self.eligible/self.frames,
            "graphics_wait_ms_per_frame":self.gfx_wait/self.frames,
            "compute_wait_ms_per_frame":self.compute_wait/self.frames});
        if self.gpu_frames>0.0 && self.ms>0.0 {
            v["gpu_timestamps"]=json!({"frames":self.gpu_frames,"graphics_ms_per_frame":self.gfx_ms/self.gpu_frames,
                "compute_ms_per_frame":self.compute_ms/self.gpu_frames,
                "overlap_ms_per_frame":self.overlap/self.gpu_frames,
                "compute_queue_busy_pct_estimate":100.0*self.compute_ms*self.frames/(self.gpu_frames*self.ms)});
        }
        v
    }
}
