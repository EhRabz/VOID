//! Benchmark validation and per-phase GPU work from the card's timestamp report.
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(super) fn adaptive(code: &str) -> bool {
    matches!(code, "V62A" | "V62AP")
}
pub(super) fn shadow(code: &str) -> bool {
    matches!(code, "V62H" | "V62HP")
}
pub(super) fn profile(code: &str) -> bool {
    adaptive(code) || shadow(code) || matches!(code, "V62" | "V62P")
}

/// Capture the difference between the first and last samples received in
/// gameplay. Ignore startup activity and reject counter resets.
pub(super) fn delta(first: &Value, last: &Value) -> Value {
    let mut d = json!({});
    if let Some(fields) = last.as_object() {
        for (k, v) in fields {
            if k == "adaptive" {
                continue;
            }
            if let (Some(a), Some(b)) = (first[k].as_u64(), v.as_u64())
                && b >= a
            {
                d[k] = json!(b - a);
            }
        }
    }
    d
}

pub(super) fn evidence(code: &str, m: &Value) -> bool {
    let p = &m["plan62"];
    let active = adaptive(code);
    if !profile(code)
        || p["adaptive"] != u8::from(active)
        || m["activity62"]["binds"].as_u64().unwrap_or(0) == 0
    {
        return false;
    }
    if shadow(code) && m["shadow62"] != true {
        return false;
    }
    if !active {
        return m["frame_graph"].is_null();
    }
    let a = &m["routing62"];
    super::render51::valid61(&m["frame_graph"], true)
        && a["frames"].as_u64().unwrap_or(0) > 0
        && a["folded"].as_u64().unwrap_or(0) > 0
        && m["activity62"]["eligible"].as_u64().unwrap_or(0) > 0
}
pub(super) fn rankable(r: &Value) -> bool {
    let Some(code) = r["canonical"].as_str() else {
        return false;
    };
    code != "PLAY" && r["status"] == "completed"
        && r["diagnostic_only"] != true
        && (code != "V61A"
            || r["measurement"]["frame_graph"]["folded"]
                .as_u64()
                .unwrap_or(0)
                > 0)
        && (!profile(code) || evidence(code, &r["measurement"]))
        && (super::render63::mode(code).is_none() || super::render63::evidence(code,&r["measurement"]))
}

// Only the heaviest zones from each interval are printed. Use a common
// denominator of all valid frames and show coverage, making each estimate
// a lower bound. Never count queue gaps as shader work.
pub(super) fn hotspots(rows: &[Value]) -> Value { aggregate(rows,false) }
pub(super) fn last_stage68(rows: &[Value]) -> Value { aggregate(rows,true) }
fn aggregate(rows: &[Value], grouped:bool) -> Value {
    let mut result = json!({});
    for phase in ["running", "camera", "stationary"] {
        let mut frames = 0u64;
        let mut totals: BTreeMap<&str, (f64, u64)> = BTreeMap::new();
        for r in rows.iter().filter(|r| r["phase"] == phase) {
            let Some((_, line)) = r["line"].as_str().and_then(|l| {
                l.split_once("the card's time by what ran (LARP_CARD_TIMES), per frame over ")
            }) else {
                continue;
            };
            let Some((count, line)) = line.split_once(" frames: graphics queue ") else {
                continue;
            };
            let Ok(n) = count.parse::<u64>() else {
                continue;
            };
            if n == 0 || !line.contains(" kinds, 0.0 marks not taken") {
                continue;
            }
            let Some((_, zones)) = line.split_once("the longest stretch in ms): ") else {
                continue;
            };
            let Some((zones, stages)) = zones.split_once("; the draws of all pipelines") else {
                continue;
            };
            if grouped {
                let Some((_, draws))=stages.split_once(" as ms a frame: ") else {continue};
                frames += n;
                for row in draws.split("; ") {
                    let Some((name,ms))=row.rsplit_once(' ') else {continue};
                    let Ok(time)=ms.trim().parse::<f64>() else {continue};
                    if time.is_finite() && time>=0.0 {
                        let entry=totals.entry(name).or_default();
                        entry.0+=time*n as f64;
                        entry.1+=n;
                    }
                }
                continue;
            }
            frames += n;
            for row in zones.split("; ") {
                let Some((work, _)) = row.rsplit_once(" (") else {
                    continue;
                };
                let Some((name, ms)) = work.rsplit_once(' ') else {
                    continue;
                };
                if !["compute ", "draws: ", "layer: ", "ray "]
                    .iter()
                    .any(|p| name.starts_with(p))
                {
                    continue;
                }
                let Ok(time) = ms.parse::<f64>() else {
                    continue;
                };
                if !time.is_finite() || time < 0. {
                    continue;
                }
                let x = totals.entry(name).or_default();
                x.0 += time * n as f64;
                x.1 += n;
            }
        }
        if frames > 0 {
            let mut ranked: Vec<_> = totals.into_iter().collect();
            ranked.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
            result[phase]=json!(ranked.iter().take(if grouped {30} else {40}).map(|(name,(total,coverage))|json!({
                "zone":name,"observed_ms_per_frame":total/frames as f64,"covered_frames":coverage,"total_frames":frames
            })).collect::<Vec<_>>());
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn incomplete_routing_and_diagnostics_do_not_rank() {
        let mut r = json!({"canonical":"V62A","status":"completed","diagnostic_only":false,"measurement":{
            "frame_graph":{"adaptive":1,"overflow":0,"secondary":99,"folded":2,"frames":9,"packets":20,"lists":20,"ops":20,"edges":10,"draws":100},
            "plan62":{"adaptive":1},"activity62":{"eligible":4,"binds":2},"routing62":{"frames":9,"folded":0}}});
        assert!(!rankable(&r));
        r["measurement"]["routing62"]["folded"] = json!(2);
        assert!(rankable(&r));
        r["diagnostic_only"] = json!(true);
        assert!(!rankable(&r));
        let d = delta(
            &json!({"folded":50,"frames":230}),
            &json!({"folded":50,"frames":1}),
        );
        assert_eq!(d["folded"], 0);
        assert!(d["frames"].is_null());
    }
    #[test]
    fn ignore_gaps_and_incomplete_windows() {
        let row = |n, m| json!({"phase":"camera","line":format!("the card's time by what ran (LARP_CARD_TIMES), per frame over {n} frames: graphics queue 7.00 ms in 2 kinds, compute queue 0.00 ms in 0 kinds, {m}.0 marks not taken (list full); the heaviest as ms a frame (stretches a frame, the longest stretch in ms): between lists 21.000 (3.0, 4.0); compute abc (compute queue) 2.500 (1.0, 4.2); the draws of all pipelines by their last stage")});
        let hot = hotspots(&[row(15, 0), row(18, 1)]);
        assert_eq!(hot["camera"][0]["zone"], "compute abc (compute queue)");
        assert_eq!(hot["camera"][0]["covered_frames"], 15);
        assert_eq!(hot["camera"][0]["observed_ms_per_frame"], 2.5);
    }
}
