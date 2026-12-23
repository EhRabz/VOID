"""Content-addressed replacement shader build cache and DXC selection."""
import hashlib, json, os, re, shutil, subprocess, sys, tempfile, time
from pathlib import Path

def digest(p):
    h=hashlib.sha256()
    with Path(p).open('rb') as f:
        for b in iter(lambda:f.read(1024*1024),b''): h.update(b)
    return h.hexdigest()

def atomic(path,data):
    path=Path(path);path.parent.mkdir(parents=True,exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=path.parent,delete=False) as f:
        tmp=Path(f.name);f.write(data)
    try: os.replace(tmp,path)
    finally: tmp.unlink(missing_ok=True)

def compiler_id(p):
    p=Path(p).resolve()
    files=[p]+[p.parent/n for n in ('dxcompiler.dll','dxil.dll') if (p.parent/n).is_file()]
    return hashlib.sha256(json.dumps([(f.name,digest(f)) for f in files]).encode()).hexdigest()

def candidates():
    seen=set()
    paths=[os.environ.get('DXC')]
    local=Path(os.environ.get('LOCALAPPDATA',''))/'VOID'/'tools'
    if local.is_dir(): paths+=list(local.glob('**/x64/dxc.exe'))
    kits=Path(os.environ.get('ProgramFiles(x86)',r'C:\Program Files (x86)'))/'Windows Kits'/'10'/'bin'
    if kits.is_dir(): paths+=sorted(kits.glob('*/x64/dxc.exe'),reverse=True)
    paths += [shutil.which('dxc'),os.environ.get('DXC_6_10')]
    for p in paths:
        if not p: continue
        p=Path(shutil.which(str(p)) or p).resolve()
        if p.is_file() and p not in seen:
            seen.add(p);yield p

def probe(p,profile):
    # Exercise actual shader compilation, not version text; validate output.
    with tempfile.TemporaryDirectory() as d:
        src=Path(d)/'probe.hlsl';out=Path(d)/'probe.dxil'
        src.write_text('[numthreads(1,1,1)] void main() {}',encoding='ascii')
        try:
            r=subprocess.run([str(p),'-nologo','-T',profile,'-E','main','-Fo',str(out),str(src)],capture_output=True,timeout=30)
            return r.returncode==0 and out.is_file() and out.read_bytes()[:4]==b'DXBC'
        except (OSError,subprocess.TimeoutExpired): return False

def configure(source,work,env):
    cache=Path(os.environ.get('LOCALAPPDATA',str(work)))/'VOID'/'build-shader-cache'
    cache.mkdir(parents=True,exist_ok=True)
    tools=list(candidates())
    if not tools: raise RuntimeError('DXC missing. Install Windows SDK or set DXC to dxc.exe.')
    ids={str(p):compiler_id(p) for p in tools}
    def supports(p,profile):
        stamp=cache/'probes'/f'{ids[str(p)]}-{profile}.json'
        try: return json.loads(stamp.read_text()) is True
        except (OSError,ValueError):
            ok=probe(p,profile)
            if ok: atomic(stamp,b'true')
            return ok
    explicit=os.environ.get('DXC')
    preferred=Path(shutil.which(explicit) or explicit).resolve() if explicit else None
    base=next((p for p in tools if p==preferred and supports(p,'cs_6_6')),None)
    if base is None: base=next((p for p in tools if supports(p,'cs_6_6')),None)
    if base is None: raise RuntimeError('No working Shader Model 6.6 DXC compiler.')
    explicit_modern=os.environ.get('DXC_6_10')
    preferred_modern=Path(shutil.which(explicit_modern) or explicit_modern).resolve() if explicit_modern else None
    modern=next((p for p in tools if p==preferred_modern and supports(p,'cs_6_10')),None)
    if modern is None: modern=next((p for p in tools if supports(p,'cs_6_10')),None)
    env['DXC']=str(base)
    if modern: env['DXC_6_10']=str(modern)
    else: env.pop('DXC_6_10',None)
    env['VOID_SM610_AVAILABLE']='1' if modern else '0'
    # 6.7 to 6.9: the compiler of the other shaders where it knows the model, else any that does.
    between={}
    for minor in (7,8,9):
        tool=next((p for p in [base,modern,*tools] if p and supports(p,f'cs_6_{minor}')),None)
        between[minor]=str(tool)
        if tool: env[f'DXC_6_{minor}']=str(tool)
        else: env.pop(f'DXC_6_{minor}',None)
    h=hashlib.sha256()
    for p in sorted((source/'shaders').rglob('*')):
        if p.is_file() and p.suffix.lower() in ('.h','.hlsli'):
            h.update(str(p.relative_to(source)).replace('\\','/').encode()+b'\0'+bytes.fromhex(digest(p)))
    # Include build flags and cache implementation in the cache identity.
    for p in (source/'apps/larp/src/replace_build_flags.rs',Path(__file__)):
        h.update(bytes.fromhex(digest(p)))
    env['VOID_SHADER_INPUTS']=h.hexdigest()
    env['VOID_DXC_IDENTITIES']=json.dumps(ids,sort_keys=True)
    env['VOID_DXC_CACHE']=str(cache/'objects')
    env['VOID_DXC_PYTHON']=sys.executable
    env['VOID_DXC_WRAPPER']=str(Path(__file__).resolve())
    stats=work/'shader-build-stats'
    shutil.rmtree(stats,ignore_errors=True);stats.mkdir(parents=True)
    env['VOID_DXC_STATS']=str(stats)
    print('DXC 6.6:',base,flush=True)
    print('DXC 6.10:',modern or 'unavailable; retaining supported 6.6 fallback',flush=True)
    print('DXC 6.7-6.9:',', '.join(f'6.{m} '+('unavailable' if t=='None' else 'ok') for m,t in between.items()),flush=True)
    print('Replacement shader workers:',env.get('LARP_DXC_JOBS','upstream automatic (max 4)'),flush=True)
    build_key=hashlib.sha256(json.dumps([ids,str(base),str(modern),between,h.hexdigest()],sort_keys=True).encode())
    for p in sorted((source/'shaders'/'replace').rglob('*')):
        if p.is_file() and p.suffix.lower() in ('.hlsl','.views','.interface'):
            build_key.update(str(p.relative_to(source)).replace('\\','/').encode()+b'\0'+bytes.fromhex(digest(p)))
    return build_key.hexdigest()

def run_cached(tool,args):
    start=time.perf_counter()
    out=Path(args[args.index('-Fo')+1])
    src=Path(args[args.index('-Fo')-1])
    # Upstream supplies one source, followed by -Fo output.
    flags=args[:args.index('-Fo')-1]
    identity=json.loads(os.environ['VOID_DXC_IDENTITIES'])[str(Path(tool).resolve())]
    key=hashlib.sha256(json.dumps([identity,os.environ['VOID_SHADER_INPUTS'],src.name,digest(src),flags],sort_keys=True).encode()).hexdigest()
    obj=Path(os.environ['VOID_DXC_CACHE'])/key[:2]/key
    meta=obj.with_suffix('.json')
    hit=False
    try:
        data=obj.read_bytes()
        hit=data[:4]==b'DXBC' and hashlib.sha256(data).hexdigest()==json.loads(meta.read_text())['sha256']
    except (OSError,ValueError,KeyError): pass
    if hit: atomic(out,data)
    else:
        r=subprocess.run([tool,*args])
        if r.returncode: return r.returncode
        data=out.read_bytes()
        if data[:4]!=b'DXBC': raise RuntimeError('DXC produced an invalid container')
        atomic(obj,data);atomic(meta,json.dumps({'sha256':hashlib.sha256(data).hexdigest()}).encode())
    stats=Path(os.environ['VOID_DXC_STATS'])
    with tempfile.NamedTemporaryFile(dir=stats,suffix='.json',delete=False) as f:
        f.write(json.dumps({'hit':hit,'seconds':time.perf_counter()-start,'shader':src.name}).encode())
    return 0

def report(work):
    rows=[json.loads(p.read_text()) for p in (work/'shader-build-stats').glob('*.json')]
    hits=sum(r['hit'] for r in rows);misses=len(rows)-hits
    print(f'Replacement shader cache: {hits} hits, {misses} compiled; cumulative worker time {sum(r["seconds"] for r in rows):.2f}s.',flush=True)
    atomic(work/'shader-build-report.json',json.dumps({'hits':hits,'misses':misses,'worker_seconds':sum(r['seconds'] for r in rows),'jobs':rows},indent=2).encode())

if __name__=='__main__':
    sys.exit(run_cached(sys.argv[1],sys.argv[2:]))
