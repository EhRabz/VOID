//! Evidence for the AY control / candidate / control queue.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// Match setup/render51.py exactly. Hash the runtime tree after installation,
/// including heap siblings and interface files, before starting the child.
pub(super) fn identity(dir: &Path) -> Result<String, String> {
    fn collect(dir: &Path, prefix: &str, out: &mut Vec<(String, PathBuf)>) -> std::io::Result<()> {
        let meta = fs::symlink_metadata(dir)?;
        #[cfg(windows)]
        let redirected = {
            use std::os::windows::fs::MetadataExt;
            meta.file_attributes() & 0x400 != 0
        };
        #[cfg(not(windows))]
        let redirected = meta.is_symlink();
        if redirected {
            return Err(std::io::Error::other("Redirected shader path"));
        }
        if meta.is_file() {
            out.push((prefix.to_owned(), dir.to_owned()));
            return Ok(());
        }
        if !meta.is_dir() {
            return Err(std::io::Error::other("Invalid shader entry"));
        }
        for entry in fs::read_dir(dir)? {
            let e = entry?;
            let name = e
                .file_name()
                .into_string()
                .map_err(|_| std::io::Error::other("Invalid shader name"))?;
            let next = if prefix.is_empty() {
                name
            } else {
                format!("{prefix}/{name}")
            };
            collect(&e.path(), &next, out)?;
        }
        Ok(())
    }
    let mut files = Vec::new();
    collect(dir, "", &mut files)
        .map_err(|e| format!("Shader tree {} unavailable. {e}", dir.display()))?;
    if files.is_empty() {
        return Err("Empty shader tree".into());
    }
    files.sort_unstable();
    let mut h = Sha256::new();
    for (name, path) in files {
        h.update(name.as_bytes());
        h.update([0]);
        h.update(Sha256::digest(fs::read(path).map_err(|e| e.to_string())?));
    }
    Ok(format!("{:x}", h.finalize()))
}

pub(super) fn fields(s: &str) -> Value {
    let mut v = json!({});
    for token in s.split_whitespace() {
        if let Some((k, n)) = token.split_once('=')
            && let Ok(value) = n.parse::<u64>()
        {
            v[k] = json!(value);
        }
    }
    v
}

pub(super) fn evidence(graph: &Value) -> bool {
    let mask = graph["loaded"].as_u64().unwrap_or(0) & graph["bound"].as_u64().unwrap_or(0);
    // Bit order is setup/render51.py NAMES. Require all seven files to have
    // loaded and all three shader classes to have reached bound pipelines.
    graph["loaded"] == 127
        && mask & 1 != 0
        && mask & 6 != 0
        && mask & 120 != 0
        && graph["fallback"] == 0
        && graph["epochs"].as_u64().is_some_and(|x| x > 0)
}

pub(super) fn valid6(g:&Value,asynchronous:bool)->bool{
    g["compiler6"]==true && g["failed"]==0 && g["nodes"].as_u64().is_some_and(|n|n>0)
        && (!asynchronous || g["compute_batches"].as_u64().is_some_and(|n|n>0))
}
/// Keep all other settings identical to the corresponding control.
pub(super) fn profile61(requested: &str, forge: bool) -> (&str, &'static str, bool) {
    if !forge {return (requested,"off",false)}
    match requested {
        "schedule-async-5-off-lpt-dynamic-nosleep-opt-integrated69" => ("schedule-async-5-off-lpt-dynamic-nosleep-opt-render6", "adaptive63", false),
        "schedule-async-5-off-lpt-dynamic-nosleep-opt-integrated69p" => ("schedule-async-5-off-lpt-dynamic-nosleep-opt-render6", "adaptive63", true),

        "schedule-async-5-off-lpt-dynamic-nosleep-opt-hot67" => ("schedule-async-5-off-lpt-dynamic-nosleep-opt-detile", "lighting65", false),
        "schedule-async-5-off-lpt-dynamic-nosleep-opt-regions68" => ("schedule-async-5-off-lpt-dynamic-nosleep-opt-detile", "lighting65", false),
        "schedule-async-5-off-lpt-dynamic-nosleep-opt-hot67p" => ("schedule-async-5-off-lpt-dynamic-nosleep-opt-detile", "lighting65", true),
        "schedule-async-5-off-lpt-dynamic-nosleep-opt-regions68p" => ("schedule-async-5-off-lpt-dynamic-nosleep-opt-detile", "lighting65", true),
        "schedule-async-5-off-lpt-dynamic-nosleep-opt-shaders66" => ("schedule-async-5-off-lpt-dynamic-nosleep-opt-detile", "shaders66", false),
        "schedule-async-5-off-lpt-dynamic-nosleep-opt-shaders66p" => ("schedule-async-5-off-lpt-dynamic-nosleep-opt-detile", "shaders66", true),
        "schedule-async-5-off-lpt-dynamic-nosleep-opt-lighting65" => ("schedule-async-5-off-lpt-dynamic-nosleep-opt-detile", "lighting65", false),
        "schedule-async-5-off-lpt-dynamic-nosleep-opt-lighting65p" => ("schedule-async-5-off-lpt-dynamic-nosleep-opt-detile", "lighting65", true),
        "schedule-async-5-off-lpt-dynamic-nosleep-opt-shader64" => ("schedule-async-5-off-lpt-dynamic-nosleep-opt-detile", "shader64", false),
        "schedule-async-5-off-lpt-dynamic-nosleep-opt-native64" => ("schedule-async-5-off-lpt-dynamic-nosleep-opt-detile", "native64", false),
        "schedule-async-5-off-lpt-dynamic-nosleep-opt-render63b" => ("schedule-async-5-off-lpt-dynamic-nosleep-opt-render6s", "batch63", false),
        "schedule-async-5-off-lpt-dynamic-nosleep-opt-render63p" => ("schedule-async-5-off-lpt-dynamic-nosleep-opt-render6s", "present63", false),
        "schedule-async-5-off-lpt-dynamic-nosleep-opt-render63c" => ("schedule-async-5-off-lpt-dynamic-nosleep-opt-render6s", "copy63", false),
        "schedule-async-5-off-lpt-dynamic-nosleep-opt-render63" => ("schedule-async-5-off-lpt-dynamic-nosleep-opt-render6s", "serial63", false),
        "schedule-async-5-off-lpt-dynamic-nosleep-opt-render63a" => ("schedule-async-5-off-lpt-dynamic-nosleep-opt-render6", "adaptive63", false),
        "schedule-async-5-off-lpt-dynamic-nosleep-opt-render63d" => ("schedule-async-5-off-lpt-dynamic-nosleep-opt-render6s", "serial63", true),
        "schedule-async-5-off-lpt-dynamic-nosleep-opt-render63ad" => ("schedule-async-5-off-lpt-dynamic-nosleep-opt-render6", "adaptive63", true),
        "schedule-async-5-off-lpt-dynamic-nosleep-opt-detilep" => ("schedule-async-5-off-lpt-dynamic-nosleep-opt-detile", "off", true),
        "schedule-async-5-off-lpt-dynamic-nosleep-opt-render6sp" => ("schedule-async-5-off-lpt-dynamic-nosleep-opt-render6s", "off", true),
        "schedule-async-5-off-lpt-dynamic-nosleep-opt-render61" => ("schedule-async-5-off-lpt-dynamic-nosleep-opt-render6s", "serial", false),
        "schedule-async-5-off-lpt-dynamic-nosleep-opt-render61a" => ("schedule-async-5-off-lpt-dynamic-nosleep-opt-render6", "adaptive", false),
        "schedule-async-5-off-lpt-dynamic-nosleep-opt-render61p" => ("schedule-async-5-off-lpt-dynamic-nosleep-opt-render6s", "serial", true),
        "schedule-async-5-off-lpt-dynamic-nosleep-opt-render61ap" => ("schedule-async-5-off-lpt-dynamic-nosleep-opt-render6", "adaptive", true),
        "schedule-async-5-off-lpt-dynamic-nosleep-opt-render62" => ("schedule-async-5-off-lpt-dynamic-nosleep-opt-render6s", "serial62", false),
        "schedule-async-5-off-lpt-dynamic-nosleep-opt-render62a" => ("schedule-async-5-off-lpt-dynamic-nosleep-opt-render6", "adaptive62", false),
        "schedule-async-5-off-lpt-dynamic-nosleep-opt-render62h" => ("schedule-async-5-off-lpt-dynamic-nosleep-opt-render6s", "shadow62", false),
        "schedule-async-5-off-lpt-dynamic-nosleep-opt-render62p" => ("schedule-async-5-off-lpt-dynamic-nosleep-opt-render6s", "serial62", true),
        "schedule-async-5-off-lpt-dynamic-nosleep-opt-render62ap" => ("schedule-async-5-off-lpt-dynamic-nosleep-opt-render6", "adaptive62", true),
        "schedule-async-5-off-lpt-dynamic-nosleep-opt-render62hp" => ("schedule-async-5-off-lpt-dynamic-nosleep-opt-render6s", "shadow62", true),
        _ => (requested, "off", false),
    }
}
pub(super) fn valid61(g: &Value, adaptive: bool) -> bool {
    let (Some(secondary),Some(folded))=(g["secondary"].as_u64(),g["folded"].as_u64()) else{return false};
    g["adaptive"] == u8::from(adaptive) && g["overflow"] == 0
        && ["frames","packets","lists","ops","edges","draws"].iter().all(|k|g[*k].as_u64().is_some_and(|n|n>0))
        && if adaptive {secondary>0 || folded>0} else {secondary==0 && folded==0}
}

pub(super) fn screen(runs: &[Value]) -> Value {
    screen_refs(&runs.iter().collect::<Vec<_>>())
}
pub(super) fn screen_refs(runs: &[&Value]) -> Value {
    let candidate_code=match runs.get(1).and_then(|r|r["canonical"].as_str()){
        Some(c @ ("V71"|"V6"|"V6S"|"V61"|"V61A"|"V62"|"V62A"|"V62H"))=>c,_=>"AY"
    };
    let v6=candidate_code!="AY";
    let mut result = json!({"screen_pass":false,"target_pct":20,"visual_equivalence":"unverified",
        "qualified":false,"note":"Requires repeat runs and matched-frame verification."});
    let mut reject = |reason: &str| {
        result["reason"] = json!(reason);
        result.clone()
    };
    if runs.len() != 3
        || !runs
            .iter()
            .zip(["T", candidate_code, "T"])
            .all(|(r, c)| r["canonical"] == c && r["status"] == "completed")
    {
        return reject("Requires three successful runs in control, candidate, control order");
    }
    let m = [0usize, 1, 2].map(|i| &runs[i]["measurement"]);
    if m[0]["renderer"] != "stock"
        || m[2]["renderer"] != "stock"
        || (if candidate_code=="V71" {
            m[1]["renderer"]!="stock" || m[1]["void70"]["active"]!=1
                || !m[0]["void70"].is_null() || !m[2]["void70"].is_null()
        } else if v6 { m[1]["renderer"]!="v6" || !valid6(&m[1]["graph"],candidate_code=="V6")
            || (matches!(candidate_code,"V61"|"V61A") && !valid61(&m[1]["frame_graph"],candidate_code=="V61A")) }
            else {m[1]["renderer"]!="ay" || !evidence(&m[1]["graph"])})
    {
        return reject("Renderer evidence incomplete");
    }
    if candidate_code=="V61A" && m[1]["frame_graph"]["folded"].as_u64().unwrap_or(0)==0 {
        return reject("No adaptive reassignment recorded");
    }
    if super::render62::profile(candidate_code) && !super::render62::evidence(candidate_code,m[1]){
        return reject("No measured 6.2 activity or no eligible work moved to graphics");
    }
    let mut phases = json!({});
    let mut control = 0.0;
    let mut candidate = 0.0;
    let mut drift = 0.0;
    let mut clean = true;
    for phase in ["running", "camera", "stationary", "combined"] {
        let [Some(a), Some(b), Some(c)] = m.map(|v| {
            v[phase]["median_fps"]
                .as_f64()
                .filter(|n| n.is_finite() && *n > 0.)
        }) else {
            return reject("Missing or invalid phase FPS");
        };
        let baseline = (a + c) / 2.0;
        let spread = (a - c).abs() / baseline * 100.0;
        clean &= m.iter().all(|v| v[phase]["dropped_intervals"] == 0);
        phases[phase] = json!({"control_fps":baseline,(match candidate_code {"V6"=>"v6_fps","AY"=>"ay_fps",_=>"candidate_fps"}):b,"gain_pct":100.0*(b/baseline-1.0),"control_spread_pct":spread});
        if phase == "combined" {
            control = baseline;
            candidate = b;
            drift = spread;
        }
    }
    let [Some(a), Some(b), Some(c)] = m.map(|v| {
        v["present_intervals"]["combined"]["one_pct_low_fps"]
            .as_f64()
            .filter(|n| *n > 0.)
    }) else {
        return reject("No valid present-return lows");
    };
    let lows = (a + c) / 2.0;
    let passed = clean && drift <= 3.0 && candidate >= control * 1.20 && b >= lows * 0.97;
    result["phases"] = phases;
    result["target_fps"] = json!(control * 1.20);
    result["gain_pct"] = json!(100.0 * (candidate / control - 1.0));
    result["frame_ms_saved"] = json!(1000.0 / control - 1000.0 / candidate);
    result["clean_intervals"] = json!(clean);
    result["control_spread_pct"] = json!(drift);
    result["low_change_pct"] = json!(100.0 * (b / lows - 1.0));
    result["screen_pass"] = json!(passed);
    result["reason"] = json!(if !clean {
        "Dropped or pending pipeline intervals"
    } else if drift > 3.0 {
        "Control drift over 3%"
    } else if b < lows * 0.97 {
        "1% low regression over 3%"
    } else if !passed {
        "Below 20% target"
    } else {
        "Performance screen only"
    });
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(code: &str, fps: f64) -> Value {
        let mut m = json!({"renderer":if code=="T"{"stock"}else{"ay"},"graph":fields("loaded=127 bound=11 fallback=0 epochs=2"),"present_intervals":{"combined":{"one_pct_low_fps":24.0}}});
        for p in ["running", "camera", "stationary", "combined"] {
            m[p] = json!({"median_fps":fps,"dropped_intervals":0});
        }
        json!({"canonical":code,"status":"completed","measurement":m})
    }
    #[test]
    fn v70_requires_two_controls_and_runtime_counters() {
        let mut r=[run("T",30.),run("V71",37.),run("T",30.)];
        r[1]["measurement"]["renderer"]=json!("stock");
        assert_eq!(screen(&r)["screen_pass"],false);
        r[1]["measurement"]["void70"]=json!({"active":1});
        assert_eq!(screen(&r)["screen_pass"],true);
        r[0]["measurement"]["void70"]=json!({"active":1});
        assert_eq!(screen(&r)["screen_pass"],false);
    }
    #[test]
    fn v6_screen(){
        let mut q=[run("T",30.),run("V6",37.),run("T",30.)];
        q[1]["measurement"]["renderer"]=json!("v6");
        q[1]["measurement"]["graph"]=json!({"nodes":10,"failed":0,"compiler6":true,"compute_batches":8});
        assert_eq!(screen(&q)["screen_pass"],true);
        q[1]["measurement"]["graph"]["compute_batches"]=json!(0);
        assert_eq!(screen(&q)["screen_pass"],false);
        assert!(!evidence(&fields("epochs=16260 loaded=127 bound=127 fallback=96")));
    }
    #[test]
    fn performance_screen_only() {
        let mut q = [run("T", 30.), run("AY", 36.), run("T", 30.)];
        let v = screen(&q);
        assert_eq!(v["screen_pass"], true);
        assert_eq!(v["qualified"], false);
        assert_eq!(screen(&q[..2])["screen_pass"], false);
        q[1] = run("AY", 35.9);
        assert_eq!(screen(&q)["screen_pass"], false);
        q[1] = run("AY", 40.);
        q[2] = run("T", 32.);
        assert_eq!(screen(&q)["screen_pass"], false);
    }
    #[test]
    fn rejects_misleading_results() {
        for (path, value) in [
            ("/graph/bound", json!(9)),
            ("/graph/fallback", json!(1)),
            ("/graph/loaded", json!(63)),
            ("/renderer", json!("stock")),
            ("/combined/dropped_intervals", json!(1)),
            ("/present_intervals/combined/one_pct_low_fps", json!(19)),
        ] {
            let mut q = [run("T", 30.), run("AY", 40.), run("T", 30.)];
            *q[1]["measurement"].pointer_mut(path).unwrap() = value;
            assert_eq!(screen(&q)["screen_pass"], false, "{path}");
        }
    }
    #[test]
    fn profiles_preserve_controls_and_isolate_timing() {
        let p: std::collections::BTreeMap<String,String>=serde_json::from_str(include_str!("autobench_profiles.json")).unwrap();
        for (name,base,mode,timing) in [
            ("V62","V6S","serial62",false),("V62A","V6","adaptive62",false),
            ("V62P","V6S","serial62",true),("V62AP","V6","adaptive62",true),
            ("V62H","V6S","shadow62",false),("V62HP","V6S","shadow62",true),
            ("TP","T","off",true),("V6SP","V6S","off",true),
            ("V61","V6S","serial",false),("V61P","V6S","serial",true),
            ("V61A","V6","adaptive",false),("V61AP","V6","adaptive",true),
        ]{
            assert_eq!(profile61(&p[name],true),(p[base].as_str(),mode,timing));
            assert_eq!(profile61(&p[name],false),(p[name].as_str(),"off",false));
        }
    }
    #[test]
    fn require_actual_routes_and_reject_overflow() {
        let mut q=[run("T",30.),run("V61A",37.),run("T",30.)];
        q[1]["measurement"]["renderer"]=json!("v6");
        q[1]["measurement"]["graph"]=json!({"nodes":10,"failed":0,"compiler6":true,"compute_batches":0});
        assert_eq!(screen(&q)["screen_pass"],false);
        q[1]["measurement"]["frame_graph"]=fields("frames=20 packets=150 lists=900 ops=1300 edges=99 draws=34 adaptive=1 overflow=0 secondary=0 folded=5");
        assert_eq!(screen(&q)["screen_pass"],true);
        q[1]["measurement"]["frame_graph"]["overflow"]=json!(1);
        assert_eq!(screen(&q)["screen_pass"],false);
        q[1]["measurement"]["frame_graph"]["overflow"]=json!(0);
        q[1]["measurement"]["frame_graph"]["folded"]=json!(0);
        assert_eq!(screen(&q)["screen_pass"],false);
        q[1]["canonical"]=json!("V61");
        assert_eq!(screen(&q)["screen_pass"],false);
        q[1]["measurement"]["frame_graph"]["adaptive"]=json!(0);
        assert_eq!(screen(&q)["screen_pass"],true);
    }
}
/// Weight queue averages by the actual number of frames per reporting
/// window. The clocks can overlap. Never sum the two to estimate frame time.
pub(super) fn queue_times(reports: &[Value]) -> Value {
    fn parse(line: &str) -> Option<(u64, f64, f64, f64)> {
        let (_, rest) = line.split_once("the card's time by what ran (LARP_CARD_TIMES), per frame over ")?;
        let (frames, rest) = rest.split_once(" frames: graphics queue ")?;
        let frames: u64 = frames.parse().ok()?;
        let number = |s: &str| s.split_whitespace().next()?.parse::<f64>().ok()
            .filter(|n| n.is_finite() && *n >= 0.);
        let graphics = number(rest)?;
        let (_, rest) = rest.split_once(" kinds, compute queue ")?;
        let secondary = number(rest)?;
        let missed = number(rest.split_once(" kinds, ")?.1)?;
        (frames>0 && graphics>0.).then_some((frames,graphics,secondary,missed))
    }
    let mut out = json!({});
    for phase in ["running","camera","stationary"] {
        let (mut frames,mut windows,mut gfx,mut second,mut incomplete)=(0u64,0u64,0.,0.,0u64);
        for r in reports.iter().filter(|r|r["phase"]==phase) {
            let Some((n,g,s,missed))=r["line"].as_str().and_then(parse) else{continue};
            if missed>0. {incomplete+=1;continue;}
            frames+=n;
            windows+=1;
            gfx+=g*n as f64;
            second+=s*n as f64;
        }
        if frames>0 {
            out[phase]=json!({"frames":frames,"windows":windows,"excluded_windows":incomplete,
                "graphics_ms_per_frame":gfx/frames as f64,"secondary_ms_per_frame":second/frames as f64});
        }
    }
    out
}

#[cfg(test)]
#[test]
fn timing_windows_use_frame_weights() {
    let row=|frames,ms,missed|json!({"phase":"camera","line":format!("the card's time by what ran (LARP_CARD_TIMES), per frame over {frames} frames: graphics queue {ms} ms in 25 kinds, compute queue 0.00 ms in 0 kinds, {missed} marks not taken")});
    let times=queue_times(&[row(100,10,0),row(300,20,0),row(400,50,1),json!({"phase":"camera","line":"other"})]);
    assert_eq!(times["camera"]["graphics_ms_per_frame"],17.5);
    assert_eq!(times["camera"]["secondary_ms_per_frame"],0.);
    assert_eq!(times["camera"]["excluded_windows"],1);
    assert!(times["running"].is_null());
}
