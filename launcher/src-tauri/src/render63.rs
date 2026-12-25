//! 6.3 mode identity, gameplay-only evidence and performance screen.
use serde_json::{Value,json};
pub(super) fn mode(c:&str)->Option<u64>{Some(match c{"V63B"=>1,"V63P"=>2,"V63C"=>3,"V63"|"V63D"=>4,"V63A"|"V63AD"|"V69"|"V69P"=>5,"V64N"=>6,"V64S"=>7,_=>return None})}
pub(super) fn adaptive(c:&str)->bool{mode(c)==Some(5)}
pub(super) fn delta(first:&Value,last:&Value)->Value{
    let mut d=super::render62::delta(first,last);
    if let Some(m)=d.as_object_mut(){m.remove("mode");m.remove("present_max_us");m.remove("swap_buffers");m.remove("native_ready");}
    d
}
pub(super) fn original_queues(g: &Value) -> bool {
    ["adaptive","overflow","folded","switches","resource_fences","barrier_merges"]
        .iter().all(|k| g[*k] == 0)
        && ["frames","packets","lists","ops","edges","draws","secondary"]
            .iter().all(|k| g[*k].as_u64().is_some_and(|n| n > 0))
}
pub(super) fn evidence(c:&str,m:&Value)->bool{
    let Some(expected)=mode(c) else{return false};
    if m["plan63"]["mode"]!=expected{return false}
    let a=&m["activity63"];
    let hit=|k|a[k].as_u64().unwrap_or(0)>0;
    let batches=hit("fused_lists")||hit("signal_saved");
    let presented=hit("presents") && m["plan63"]["swap_buffers"]==3;
    match expected{
        1=>batches,
        2=>presented,
        3=>hit("copy_saved"),
        4=>presented&&(batches||hit("copy_saved")),
        5 if matches!(c,"V69"|"V69P")=>m["plan63"]["integrated69"]==1
            && m["plan63"]["original_queues"]==1 && original_queues(&m["frame_graph"])
            && m["dlss_quality68"]==true && hit("presents") && a["offload"]==0
            && m["routing62"]["secondary"].as_u64().is_some_and(|n|n>0),
        5=>hit("samples")&&hit("known")&&hit("offload")&&m["routing62"]["folded"].as_u64().unwrap_or(0)>0,
        6=>m["plan63"]["native_ready"]==1&&hit("native_jobs")&&hit("native_done"),
        7=>m["plan63"]["shader_folds"].as_u64().unwrap_or(0)>0,
        _=>false
    }
}
pub(super) fn screens(runs:&[Value],complete:bool)->Value{
    let mut out=Vec::new();
    for (i,r) in runs.iter().enumerate(){
        let Some(c)=r["canonical"].as_str() else{continue};
        if mode(c).is_none()||r["diagnostic_only"]==true{continue}
        let mut row=json!({"canonical":c,"leg":i+1,"qualified":false,"screen_pass":false,"visual_equivalence":"unverified","ranked":super::render62::rankable(r)});
        // Always compare with T for global target; compare with V6S where
        // available for the isolated serial change.
        for control in ["T",if adaptive(c){"V6"}else if matches!(mode(c),Some(6|7)){"T"}else{"V6S"}]{
            let before=runs[..i].iter().rev().find(|x|x["canonical"]==control&&x["status"]=="completed");
            let after=runs[i+1..].iter().find(|x|x["canonical"]==control&&x["status"]=="completed");
            let fps=|v:&Value| v["measurement"]["combined"]["median_fps"].as_f64().filter(|n|n.is_finite()&&*n>0.);
            if let (Some(a),Some(b),Some(n))=(before,after,fps(r)){
                if let (Some(x),Some(y))=(fps(a),fps(b)){
                    let base=(x+y)/2.;let spread=(x-y).abs()/base*100.;
                    let gain=(n/base-1.)*100.;
                    let low=|v:&Value|v["measurement"]["present_intervals"]["combined"]["one_pct_low_fps"].as_f64().filter(|n|n.is_finite()&&*n>0.);
                    let low_gain=match(low(a),low(b),low(r)){(Some(x),Some(y),Some(z))=>Some((z/((x+y)/2.)-1.)*100.),_=>None};
                    let quality_ok=c!="V69"||[a,b,r].iter().all(|v|v["measurement"]["dlss_quality68"]==true);
                    row["quality_settings_match"]=json!(quality_ok);
                    let clean=[a,b,r].iter().all(|v|["running","camera","stationary","combined"].iter().all(|p|v["measurement"][*p]["dropped_intervals"]==0));
                    row[control]=json!({"control_fps":base,"candidate_fps":n,"gain_pct":gain,"control_spread_pct":spread,"low_change_pct":low_gain,"clean_intervals":clean});
                    if control=="T"{
                        row["screen_pass"]=json!(complete&&quality_ok&&super::render62::rankable(r)&&clean&&spread<=3.&&gain>=20.&&low_gain.is_some_and(|x|x>=-3.));
                    }
                }
            }
        }
        row["reason"]=json!(if !super::render62::rankable(r){"No verified optimization activity or incomplete run"}else if row["screen_pass"]==true{"Performance screen only; repeat and compare frames"}else{"Below target or missing matched controls"});
        out.push(row);
    }
    json!(out)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn no_inactive_ranking(){
        let mut m=json!({"plan63":{"mode":5},"activity63":{"samples":9,"known":4,"offload":0},"routing62":{"folded":9}});
        assert!(!evidence("V63A",&m));m["activity63"]["offload"]=1.into();assert!(evidence("V63A",&m));
        assert!(!evidence("V63",&m));
    }
    #[test]
    fn guarded_evidence_needs_actual_secondary_work_without_migration() {
        let mut m=json!({"plan63":{"mode":5,"integrated69":1,"original_queues":1},
            "frame_graph":{"adaptive":0,"overflow":0,"folded":0,"switches":0,
                "resource_fences":0,"barrier_merges":0,"frames":3,"packets":2,
                "lists":1,"ops":1,"edges":1,"draws":1,"secondary":1},
            "activity63":{"presents":3,"offload":0},"routing62":{"secondary":1},
            "dlss_quality68":true});
        assert!(evidence("V69",&m));
        assert!(evidence("V69P",&m));
        m["frame_graph"]["switches"]=json!(1);
        assert!(!evidence("V69",&m));
    }
    #[test]fn profiles_and_evidence(){
        let p:std::collections::BTreeMap<String,String>=serde_json::from_str(include_str!("autobench_profiles.json")).unwrap();
        for (c,b,g,t) in [("V69","V6","adaptive63",false),("V69P","V6","adaptive63",true),("V63B","V6S","batch63",false),("V63P","V6S","present63",false),("V63C","V6S","copy63",false),("V63","V6S","serial63",false),("V63A","V6","adaptive63",false),("V63D","V6S","serial63",true),("V63AD","V6","adaptive63",true),("V64N","T","native64",false),("V64S","T","shader64",false)]{
            assert_eq!(super::super::graph_checks::profile61(&p[c],true),(p[b].as_str(),g,t));
        }
        let m=json!({"plan63":{"mode":3},"activity63":{"copy_regions":50,"copy_saved":0}});
        assert!(!evidence("V63C",&m));
        let mut n=json!({"plan63":{"mode":6,"native_ready":1},"activity63":{"native_jobs":20,"native_done":0}});
        assert!(!evidence("V64N",&n));n["activity63"]["native_done"]=20.into();assert!(evidence("V64N",&n));
        let mut m=json!({"plan63":{"mode":2,"swap_buffers":2},"activity63":{"presents":10}});
        assert!(!evidence("V63P",&m));m["plan63"]["swap_buffers"]=3.into();assert!(evidence("V63P",&m));
    }
}
