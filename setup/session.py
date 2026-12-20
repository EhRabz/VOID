"""Timestamped session diagnostics; no interpolation of unsupported GPU data."""
import csv, datetime as dt, math, re, statistics
from collections import defaultdict
STAMP=re.compile(r'^(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?Z)')
HOST=re.compile(r'([\d.]+) fps, ([\d.]+) ms/frame \(([\d.]+) ms preparing:.*?(\d+) draws/frame; dropped per frame: (\d+) without a host pipeline \((\d+) being made\), (\d+) indirect executions; the card about (\d+)% busy')
PACING=re.compile(r'times between presents over (\d+) frames: shortest ([\d.]+) ms, median ([\d.]+), 95th percentile ([\d.]+), 99th ([\d.]+), longest ([\d.]+); change from one to the next: median ([\d.]+) ms, 95th percentile ([\d.]+), largest ([\d.]+)')
GPU_TIME=re.compile(r'; ([\d.]+) ms on the GPU;')
MEM=re.compile(r"card's own in use (\d+) MB of a budget of (\d+) MB")
GPU=re.compile(r'^\[VOID_GPU\] unix_ms=(\d+) csv=(.*)$')
REFLEX=re.compile(r'Reflex: (\d+) sleeps before a game tick since the last line, ([\d.]+) ms on average')
FIELDS=['index','uuid','name','temperature_c','graphics_mhz','memory_mhz','gpu_percent','vram_mib','total_mib','power_w','pstate']
def num(x):
    try:
        v=float(x);return v if math.isfinite(v) and v>=0 else None
    except (ValueError,TypeError):return None
def avg(rows,key):
    a=[r[key] for r in rows if r.get(key) is not None];return round(statistics.mean(a),3) if a else None
class Session:
    def __init__(self):self.rows=[];self.gpu=[];self.last=None;self.errors=[];self.invalid_gpu=0;self.pacing=None
    def add(self,line):
        g=GPU.match(line)
        if g:
            try:
                v=[x.strip() for x in next(csv.reader([g[2]]))]
                if len(v)!=len(FIELDS) or not v[0].isdigit() or not v[1].startswith('GPU-'):raise ValueError()
                r=dict(zip(FIELDS,v));r['index']=int(r['index']);r['unix_ms']=int(g[1]);
                for k in FIELDS[3:-1]:r[k]=num(r[k])
                self.gpu.append(r)
            except (ValueError,csv.Error,StopIteration):self.invalid_gpu+=1
            return
        if line.startswith('[VOID_GPU] unavailable:'):self.errors.append(line);return
        t=STAMP.match(line)
        if not t:return
        try:ts=round(dt.datetime.fromisoformat(t[1].replace('Z','+00:00')).timestamp()*1000)
        except ValueError:return
        p=PACING.search(line)
        if p:
            self.pacing=(ts,dict(zip(('frames','shortest_ms','present_median_ms','present_p95_ms','present_p99_ms','present_longest_ms','delta_median_ms','delta_p95_ms','delta_max_ms'),[int(p[1]),*map(float,p.groups()[1:])])));return
        h=HOST.search(line)
        if h:
            fps,ms,prep=map(float,h.groups()[:3]);draws,dropped,pending,indirect,busy=map(int,h.groups()[3:]);
            if not all(math.isfinite(v) for v in (fps,ms,prep)):return
            self.last={'unix_ms':ts,'fps':fps,'frame_ms':ms,'prep_ms':prep,'draws':draws,'dropped':dropped,'pending':pending,'indirect':indirect,'gpu_busy':busy,'eligible':draws>=1000 and dropped==pending==0 and 0<ms<150 and busy>=85,'vram_mib':None,'budget_mib':None,'reflex_sleep_ms':None}
            self.last.update(dict.fromkeys(('frames','shortest_ms','present_median_ms','present_p95_ms','present_p99_ms','present_longest_ms','delta_median_ms','delta_p95_ms','delta_max_ms','reported_gpu_ms')))
            if self.pacing and 0<=ts-self.pacing[0]<=1000:self.last.update(self.pacing[1])
            self.pacing=None
            g=GPU_TIME.search(line)
            if g:self.last['reported_gpu_ms']=num(g[1])
            self.rows.append(self.last);return
        if self.last is None or not 0<=ts-self.last['unix_ms']<=1000:return
        m=MEM.search(line)
        if m:self.last.update(vram_mib=int(m[1]),budget_mib=int(m[2]))
        r=REFLEX.search(line)
        if r:self.last['reflex_sleep_ms']=float(r[2])
    def result(self,adapter=None):
        rows=sorted(self.rows,key=lambda x:x['unix_ms']); eligible=[x for x in rows if x['eligible']]
        start=eligible[0]['unix_ms'] if eligible else (rows[0]['unix_ms'] if rows else (min(x['unix_ms'] for x in self.gpu) if self.gpu else None))
        if start is None:return None
        for r in rows:r['seconds']=round((r['unix_ms']-start)/1000,3)
        gpu=sorted(self.gpu,key=lambda x:x['unix_ms']);devices={x['uuid']:x['name'] for x in gpu};matching=[k for k,v in devices.items() if adapter and v.casefold()==adapter.casefold()];selected=matching[0] if len(matching)==1 else None
        for r in gpu:r['seconds']=round((r['unix_ms']-start)/1000,3)
        selected_gpu=[r for r in gpu if r['uuid']==selected] if selected else []
        buckets=defaultdict(list)
        for r in eligible:buckets[int(r['seconds']//60)].append(r)
        minutes=[]
        for i,b in sorted(buckets.items()):
            s=i*60;e=s+60;g=[r for r in selected_gpu if s<=r['seconds']<e];minutes.append({'minute':i+1,'intervals':len(b),'fps':avg(b,'fps'),'draws':avg(b,'draws'),'prep_ms':avg(b,'prep_ms'),'present_p95_ms':avg(b,'present_p95_ms'),'present_p99_ms':avg(b,'present_p99_ms'),'delta_p95_ms':avg(b,'delta_p95_ms'),'reported_gpu_ms':avg(b,'reported_gpu_ms'),'vram_mib':avg(b,'vram_mib'),'temperature_c':avg(g,'temperature_c'),'graphics_mhz':avg(g,'graphics_mhz'),'power_w':avg(g,'power_w'),'gpu_samples':len(g)})
        # Compare the first and last thirds by draw-count strata; a proxy, not a causal test.
        matched=None
        if len(eligible)>=18 and eligible[-1]['seconds']>=120:
            end=eligible[-1]['seconds'];groups=[defaultdict(list),defaultdict(list)]
            for r in eligible:
                side=0 if r['seconds']<=end/3 else 1 if r['seconds']>=end*2/3 else None
                if side is not None:groups[side][(r['draws']//1000,r['indirect']//100)].append(r['frame_ms'])
            common=[k for k in groups[0] if min(len(groups[0][k]),len(groups[1].get(k,[])))>=2];weights={k:min(len(groups[0][k]),len(groups[1][k])) for k in common};n=sum(weights.values())
            if n>=6:
                early,late=[sum(statistics.median(g[k])*weights[k] for k in common)/n for g in groups];matched={'early_ms':round(early,3),'late_ms':round(late,3),'change_pct':round((late/early-1)*100,2),'balanced_intervals':n,'strata':len(common)}
        return {'origin_unix_ms':start,'samples':rows,'gpu':gpu,'gpu_selected':selected,'devices':devices,'gpu_errors':self.errors,'invalid_gpu':self.invalid_gpu,'minutes':minutes,'matched_early_late':matched,'limitations':'FPS is logged interval throughput. Pacing percentiles are per-report values, not pooled session percentiles. Reported GPU ms is the host meter field, not extra GPU frame time. GPU samples are independent device-level driver polls; no proof of thermal throttling or leak. Matching draw/indirect counts does not guarantee equal work. No device selected if adapter name is ambiguous or unmatched.'}
