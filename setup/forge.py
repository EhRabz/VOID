"""VOID Forge: offline, frame-weighted GPU cost analysis. Standard library only."""
import argparse, csv, hashlib, json, math, re, statistics, sys
from pathlib import Path
from recall import Audit, ResidencyAudit
from schedule import ScheduleAudit
from session import Session

ANSI = re.compile(r'\x1b\[[0-?]*[ -/]*[@-~]')
HEADER = re.compile(r"the card's time by what ran \(LARP_CARD_TIMES\), per frame over (\d+) frames: graphics queue ([\d.]+) ms in (\d+) kinds, compute queue ([\d.]+) ms in (\d+) kinds, ([\d.]+) marks not taken \(list full\); the heaviest as ms a frame \(stretches a frame, the longest stretch in ms\): (.*?); the draws of all pipelines by their last stage's program \(the pixel program where there is one\), the heaviest thirty of (\d+) as ms a frame: (.*)$")
COST = re.compile(r'^(.+?) ([\d.]+) \(([\d.]+), ([\d.]+)\)$')
DRAW = re.compile(r'^(.+?) ([\d.]+)$')
HASH = re.compile(r'(?<![0-9a-fA-F])[0-9a-fA-F]{16,64}(?![0-9a-fA-F])')

HOST = re.compile(r"([\d.]+) fps, ([\d.]+) ms/frame \(([\d.]+) ms preparing:")
ADAPTER = re.compile(r"host device: selected high-performance adapter adapter=(.*?) vendor=")
DRIVER = re.compile(r"driver (\d+(?:\.\d+)+) \(needs")

def parse(path):
    frames=0; intervals=0; marks=0.; queue=[0.,0.]; invalid=0; metadata={}; rows={'workloads':{},'draw_programs':{}}; full_counts=[]; adapter=None; driver=None; host=[]; last_host=None; native=[]; samples=[]; ended=False; crash=False
    audit=Audit(); residency=ResidencyAudit(); scheduling=ScheduleAudit(); session=Session()
    with path.open(encoding='utf-8',errors='replace') as stream:
        for raw in stream:
            line=ANSI.sub('',raw).strip().strip('*')
            audit.add(line); residency.add(line); scheduling.add(line); session.add(line)
            if line.startswith("[VOID] Play ended"): ended=True
            if "0xC0000005" in line or "0xc0000005" in line or "watchdog timeout" in line.lower(): crash=True
            a=ADAPTER.search(line)
            if a: adapter=a[1].strip('"')
            d=DRIVER.search(line)
            if d: driver=d[1]
            h=HOST.search(line)
            if h:
                last_host=tuple(map(float,h.groups()))
                gameplay=re.search(r'(\d+) draws/frame; dropped per frame: (\d+) without a host pipeline \((\d+) being made\), (\d+) indirect executions; the card about (\d+)% busy',line)
                if gameplay:
                    draws,dropped,pending,indirect,busy=map(int,gameplay.groups())
                    if draws>=1000 and dropped==pending==0 and 0<last_host[1]<150 and busy>=85:
                        native.append(last_host)
                        samples.append(dict(fps=last_host[0],ms=last_host[1],prep_ms=last_host[2],draws=draws,indirect=indirect,busy=busy))
            if line.startswith('[Forge] '):
                try:
                    item=json.loads(line[8:])
                    if isinstance(item,dict): metadata.update(item)
                except (ValueError,TypeError): pass
            if "the card's time by what ran (LARP_CARD_TIMES)" not in line: continue
            m=HEADER.search(line)
            if not m: invalid+=1; continue
            n,g,ng,c,nc,missing,top,nd,draw=m.groups(); n=int(n)
            if n<=0: invalid+=1; continue
            frames+=n; intervals+=1;
            if last_host is not None: host.append(last_host);last_host=None
            queue[0]+=float(g)*n; queue[1]+=float(c)*n; marks+=float(missing)*n; full_counts.append(int(nd))
            for kind,segment,pattern in [('workloads',top,COST),('draw_programs',draw,DRAW)]:
                seen=set()
                for part in segment.split('; '):
                    hit=pattern.fullmatch(part.strip());
                    if not hit: continue
                    name=hit[1]; ms=float(hit[2]);
                    if name in seen or not math.isfinite(ms): continue
                    seen.add(name); entry=rows[kind].setdefault(name,[0.,0,0,0.]); entry[0]+=ms*n; entry[1]+=n;entry[2]+=1;entry[3]=max(entry[3],ms)
    def rank(table):
        return sorted([dict(name=k,hashes=HASH.findall(k),observed_ms=round(v[0]/frames,4),when_listed_ms=round(v[0]/v[1],4),coverage=round(v[1]/frames,4),intervals=v[2],peak_interval_ms=v[3]) for k,v in table.items()],key=lambda x:-x['observed_ms']) if frames else []
    ranked={k:rank(v) for k,v in rows.items()}
    return dict(schema=2,session=session.result(adapter),schedule=scheduling.result(),recall=audit.result(),residency=residency.result(),source=path.name,metadata=metadata,frames=frames,intervals=intervals,unparsed_reports=invalid,missing_marks_per_frame=round(marks/frames,3) if frames else None,graphics_queue_ms=round(queue[0]/frames,3) if frames else None,compute_queue_ms=round(queue[1]/frames,3) if frames else None,adapter=adapter,driver=driver,host_intervals=len(host),median_native_fps=statistics.median(x[0] for x in host) if host else None,median_frame_ms=statistics.median(x[1] for x in host) if host else None,native_gameplay_intervals=len(native),native_samples=samples,ended=ended,crash_indicated=crash,median_draws=statistics.median(x["draws"] for x in samples) if samples else None,native_gameplay_median_fps=statistics.median(x[0] for x in native) if native else None,native_gameplay_median_ms=statistics.median(x[1] for x in native) if native else None,**ranked)

def candidates(r, shaders=None):
    replacements=set()
    if shaders and shaders.is_dir():
        for p in shaders.rglob('*.dxil'):
            h=p.name.split('.')[0].lower()
            if HASH.fullmatch(h): replacements.add(h)
    # The aggregated last-stage draw costs and pipeline costs overlap. Only use
    # last-stage entries for draws, and individual non-draw compute entries.
    rows=list(r['draw_programs']) + [x for x in r['workloads'] if 'compute' in x['name'].lower() and 'draw' not in x['name'].lower() and 'dispatch' in x['name'].lower()]
    found={}
    for x in rows:
        hs=x['hashes']
        if len(hs)!=1: continue
        h=hs[0].lower()
        if h in found and found[h]['observed_ms']>=x['observed_ms']: continue
        stage='compute' if 'compute' in x['name'].lower() else 'last draw stage'
        found[h]={**x,'replacement':h in replacements,'strategy':('Audit existing replacement' if h in replacements else 'Inspect translation and candidate constants') + ('; check workgroup/loads' if stage=='compute' else '; check uniform branches/registers')}
    return sorted(found.values(),key=lambda x:(-x['observed_ms'],x['name']))

def report(path, out, shaders=None):
    r=parse(path)
    if r['metadata'].get('forge_mode') in ('recall','recall-adaptive') and not r['recall']: raise ValueError('No Recall audit reports found. Build the Recall engine and run Recall audit for at least 30 seconds.')
    if r['metadata'].get('residency_policy') and r['metadata'].get('forge_mode') in ('recall','recall-adaptive'):
        expected='adaptive' if r['metadata']['forge_mode']=='recall-adaptive' else 'lru'
        if not r['residency'] or r['residency']['policy']!=expected or r['residency']['invalid']: raise ValueError('Missing, invalid or mismatched Recall residency telemetry.')
    if str(r['metadata'].get('forge_mode','')).startswith('schedule-'):
        expected='memo' if r['metadata']['forge_mode']=='schedule-memo' else 'baseline'
        if not r['schedule'] or not r['schedule']['complete'] or r['schedule']['invalid'] or r['schedule']['policy']!=expected: raise ValueError('Missing or mismatched scheduling telemetry; build VOID 3.3 engine first.')
    if not r['frames'] and r['metadata'].get('forge_mode') in ('native','recall','recall-adaptive','schedule-baseline','schedule-memo','schedule-independent','schedule-reflex-nosleep') and (r['native_gameplay_intervals'] or r['recall']):
        r['median_native_fps']=r['native_gameplay_median_fps'];r['median_frame_ms']=r['native_gameplay_median_ms']
    elif not r['frames']: raise ValueError('No supported GPU timing reports found. Run a Forge profiling session and play until timing reports appear.')
    r['candidates']=candidates(r,shaders)
    with path.open('rb') as f:
        digest=hashlib.sha256()
        for block in iter(lambda:f.read(1024*1024),b''): digest.update(block)
    r['source_sha256']=digest.hexdigest()
    r['limitations']=['Top-40/top-30 truncated timing reports: observed costs are lower bounds, not complete GPU work.', 'GPU queue times may overlap and must not be added to calculate frame time.', 'Native samples require >=85% GPU busy, >=1000 draws, no dropped/pending pipelines, and frame time <150 ms. Logged interval medians are not per-frame percentiles; gameplay variation and capture overhead may affect them.', 'Candidates are ranked hypotheses, not generated or validated optimizations.']
    out.mkdir(parents=True,exist_ok=True)
    stem=path.stem; target=out/(stem+'.json'); target.write_text(json.dumps(r,indent=2),encoding='utf-8')
    for kind in ('workloads','draw_programs','candidates'):
        with (out/(stem+'-'+kind+'.csv')).open('w',newline='',encoding='utf-8') as f:
            w=csv.DictWriter(f,fieldnames=['name','hashes','observed_ms','when_listed_ms','coverage','intervals','peak_interval_ms']+(['replacement','strategy'] if kind=='candidates' else [])); w.writeheader();w.writerows(r[kind])
    if r['session']:
        for kind, rows in [('session',r['session']['samples']),('gpu',r['session']['gpu']),('minutes',r['session']['minutes'])]:
            if rows:
                with (out/(stem+'-'+kind+'.csv')).open('w',newline='',encoding='utf-8') as f:
                    w=csv.DictWriter(f,fieldnames=list(rows[0]));w.writeheader();w.writerows(rows)
    return r

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('log',type=Path);p.add_argument('--out',type=Path,required=True);p.add_argument('--shaders',type=Path);a=p.parse_args();print(json.dumps(report(a.log,a.out,a.shaders),ensure_ascii=True,allow_nan=False))
if __name__=='__main__':
    try: main()
    except (OSError,ValueError) as e: print(str(e),file=sys.stderr);sys.exit(1)
