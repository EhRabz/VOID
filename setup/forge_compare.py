"""Advisory A/B comparison of matched workload strata, never auto-promotes shaders."""
import argparse, json, math, statistics, sys
from collections import defaultdict
from pathlib import Path

def strata(samples):
    groups=defaultdict(list)
    for x in samples:
        # Draw/indirect counts are proxies for scene complexity, not exact matching.
        if x['draws']>=1000 and x['busy']>=85 and 0<x['ms']<150:
            groups[(x['draws']//1000,x['indirect']//100)].append(x['ms'])
    return groups

def compare(reports):
    if len(reports) not in (3,4): raise ValueError('Use A1 B1 B2 [A2]; three runs are provisional only.')
    variant=reports[1].get('metadata',{}).get('variant')
    if variant not in ('shadow-bitplane-v1','shadow-control-v2','foliage-late-v1'): raise ValueError('Run 2 must select a supported candidate.')
    expected=['stock',variant,variant,'stock'][:len(reports)]
    baseline=reports[0]; meta=baseline.get('metadata',{})
    keys=('version','profile','values','optional','dynamic_pop','forge_mode','probe_every','xess_fg','native_mods_disabled','cache_policy')
    for i,(r,v) in enumerate(zip(reports,expected),1):
        m=r.get('metadata',{})
        if m.get('variant')!=v: raise ValueError(f'Run {i}: expected {v}')
        if m.get('forge_mode')!='native': raise ValueError('Use Native benchmark mode.')
        if any(m.get(k)!=meta.get(k) for k in keys): raise ValueError(f'Run {i}: settings differ')
        if not baseline.get('adapter') or not baseline.get('driver') or any(r.get(k)!=baseline.get(k) for k in ('adapter','driver')): raise ValueError('GPU/driver identity missing or changed')
        if r.get('native_gameplay_intervals',0)<12: raise ValueError(f'Run {i}: need at least 12 eligible gameplay intervals')
        ms=r.get('native_gameplay_median_ms')
        if not isinstance(ms,(float,int)) or not math.isfinite(ms) or ms<=0: raise ValueError(f'Run {i}: missing frame-time measurement')
        if r.get('crash_indicated'): raise ValueError(f'Run {i}: crash marker; exclude the run')
        if not r.get('native_samples'): raise ValueError('Reanalyze logs with Forge 3.1.1 for workload samples.')
    if len({r.get('source_sha256') for r in reports})!=len(reports) or any(not r.get('source_sha256') for r in reports): raise ValueError('Use distinct captures')
    if reports[1]['metadata'].get('candidate_hashes')!=reports[2]['metadata'].get('candidate_hashes'): raise ValueError('Candidate binaries changed between runs')
    groups=[strata(r['native_samples']) for r in reports]
    common=sorted(set.intersection(*(set(g) for g in groups)))
    common=[k for k in common if min(len(g[k]) for g in groups)>=2]
    weights={k:min(len(g[k]) for g in groups) for k in common}
    support=sum(weights.values())
    coverage=[sum(len(g[k]) for k in common)/len(r['native_samples']) for g,r in zip(groups,reports)]
    raw=[r['native_gameplay_median_ms'] for r in reports]
    result={'variant':variant,'runs':len(reports),'raw_medians_ms':raw,'matched_strata':len(common),'balanced_intervals_per_run':support,'matched_coverage':coverage,'matched_medians_weighted_ms':None,'advisory':'Inconclusive: too little comparable gameplay','limitations':'1,000-draw / 100-indirect bins, GPU busy >=85%; same draw counts do not prove equivalent scene, weather or effects. Median intervals, not per-frame percentiles. Warm both pipeline caches; verify visuals. Never auto-promotes.'}
    if support<6 or min(coverage)<.4: return result
    matched=[sum(weights[k]*statistics.median(g[k]) for k in common)/support for g in groups]
    a=statistics.mean([matched[0]]+([matched[3]] if len(matched)==4 else []));b=statistics.mean(matched[1:3]);gain=100*(a-b)/a
    spread=max(abs(matched[1]-matched[2])/b,abs(matched[0]-matched[3])/a if len(matched)==4 else 0)*100
    both=matched[1]<matched[0] and len(matched)==4 and matched[2]<matched[3]
    eligible=len(reports)==4 and all(r.get('ended') for r in reports) and meta.get('cache_policy')=='shared-assets-isolated-pipelines-v1' and bool(reports[1]['metadata'].get('candidate_hashes'))
    result.update(matched_medians_weighted_ms=matched,stock_matched_ms=a,candidate_matched_ms=b,frame_time_reduction_pct=gain,max_within_variant_spread_pct=spread,candidate_faster_in_both_pairs=both,advisory=('Candidate merits repeat and visual review' if eligible and both and gain>max(2,spread) else 'Provisional or inconclusive: retain stock'))
    return result

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('reports',nargs='+',type=Path);args=p.parse_args();print(json.dumps(compare([json.loads(x.read_text(encoding='utf-8')) for x in args.reports]),indent=2))
if __name__=='__main__':
    try: main()
    except (OSError,ValueError,KeyError) as e: print(str(e),file=sys.stderr);sys.exit(1)
