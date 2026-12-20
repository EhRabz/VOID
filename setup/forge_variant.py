"""Build independent Forge shader candidates; stock is never modified."""
from pathlib import Path
import hashlib, json, os, re, shutil, subprocess, sys, tempfile, zipfile
from void_engine import ROOT, WORK, COMMIT, blob, archive_prefix

SHADER = '191ecaed66eea3b1.compute'
SOURCE = 'shaders/replace/'+SHADER+'.hlsl'
SOURCE_HASH = '0fcaed955f52f4e63ef35cb7e56ea9a86b6546a3'
VARIANTS = {
    'shadow-bitplane-v1': (SHADER, SOURCE_HASH, 'cs_6_6'),
    'shadow-exact-combo-v3': (SHADER, SOURCE_HASH, 'cs_6_6'),
    'shadow-control-v2': (SHADER, SOURCE_HASH, 'cs_6_6'),
    'foliage-late-v1': ('d9fcb8a4425fc59b.pixel', 'de34f441c3de636b4d61786610152e7f2cce8665', 'ps_6_6'),
}
RUNTIME = Path(os.environ.get('VOID_FORGE_RUNTIME_ROOT', str(ROOT)))
STOCK = RUNTIME/'bin'/'shader-replace'
TABLE = (0x0,0x1,0x4,0x2,0x40,0x10,0x80,0x8,0x1000,0x200,0x4000,0x8000,0x18000,0x5,0x8001,0x18001,0x3,0x1001,0xc,0x2c,0xa,0x422,0x622,0x240,0x8040,0x8200,0x21000,0x21010,0x40000,0x2020,0,0)

def planes(table=TABLE):
    return [(b,sum(((v>>b)&1)<<i for i,v in enumerate(table))) for b in range(32) if any(v&(1<<b) for v in table)]

def specialize(s):
    match=re.search(r'static const uint MAT_FLAGS\[32\] = \{([^}]+)\};',s)
    if not match or tuple(int(x,16) for x in re.findall(r'0x([0-9a-fA-F]+)u',match[1]))!=TABLE:
        raise ValueError('Material table differs from pinned source')
    use='v17 = MAT_FLAGS[v27];'
    if s.count(use)!=1 or s.count('v27 = 0x1fu & v11;')!=1 or s.count('MAT_FLAGS')!=2:
        raise ValueError('Material LUT usage differs from pinned source')
    p=planes()
    assert all(sum(((mask>>i)&1)<<b for b,mask in p)==v for i,v in enumerate(TABLE))
    expr=' |\n        '.join(f'(((0x{mask:08x}u >> i) & 1u) << {b}u)' for b,mask in p)
    body='// VOID Forge: exact integer bit-plane specialization for indices 0..31.\nuint void_material_flags(uint i) {\n    return '+expr+';\n}'
    return (s[:match.start()]+body+s[match.end():]).replace(use,'v17 = void_material_flags(v27);')

def sha(p): return hashlib.sha256(p.read_bytes()).hexdigest()
def compiler():
    if os.getenv('DXC'): return os.environ['DXC']
    from shader_build import candidates, probe
    found=next((p for p in candidates() if probe(p,'cs_6_6')),None)
    if found is not None: return str(found)
    kits=Path(os.environ.get('ProgramFiles(x86)',r'C:\Program Files (x86)'))/'Windows Kits'/'10'/'bin'
    found=sorted(kits.glob('*/x64/dxc.exe'),key=lambda p:tuple(int(n) for n in p.parent.parent.name.split('.') if n.isdigit()),reverse=True)
    return str(found[0]) if found else shutil.which('dxc') or (_ for _ in ()).throw(RuntimeError('DXC not found. Install Windows SDK or set DXC.'))

def exact(s, a, b):
    if s.count(a)!=1: raise ValueError('Unexpected source anchor: '+a[:100])
    return s.replace(a,b,1)

def shadow_control(s):
    # For all uint n, floor(n * 0x38e38e39 / 2^33) == floor(n/9).
    # Replace the two multiply-high / shift / multiply / subtract sequences.
    for addrs in [('02778','02784','02788','02790'),('05e00','05e0c','05e10','05e18')]:
        a,b,c,d=addrs
        old=f"        if (ex) v28 = mul_hi_u32(0x38e38e39u, v27); // {a}\n        if (ex) v28 = v28 >> (0x1u & 31u); // {b}\n        if (ex) v28 = (v28 << (0x3u & 31u)) + v28; // {c}\n        if (ex) v28 = v27 - v28; // {d}"
        s=exact(s,old,f'        if (ex) v28 = v27 % 9u; // VOID: exact unsigned remainder {a}-{d}')
    # Collapse contiguous predicated register assignments only. No ex writes,
    # resource writes, barriers, control flow, or wave operations moved.
    pat=re.compile(r'(?m)^(?:        if \(ex\) (?:[vs]\d+) = [^;\n{}]+;[ \t]*// [^\n]*\n){2,}')
    def merge(m):
        lines=m[0].splitlines()
        return '        if (ex) {\n'+''.join('            '+x.removeprefix('        if (ex) ')+'\n' for x in lines)+'        }\n'
    s,n=pat.subn(merge,s)
    if n<10: raise ValueError('Expected many contiguous register blocks in pinned shadow shader')
    return s

def foliage_late(s):
    # All reads are read-only; keep Sample/LOD and quad normal derivatives
    # on surviving quads before the final per-pixel discard. Defer velocity,
    # view-vector/Fresnel/roughness and tint work until after that discard.
    def cut(a,b):
        nonlocal s
        if s.count(a)!=1 or s.count(b)!=1: raise ValueError('Foliage source anchor mismatch: '+a)
        i=s.index(a);j=s.index(b,i+len(a)); block=s[i:j];s=s[:i]+s[j:];return block
    velocity=cut('    float2 jitter  =','    float  c_20_w')
    roughness=cut('    float  c_100_x =','    float3 vcol_rgb')
    tint=cut('    float3 vcol_rgb','    float a_640_628')
    # Move the complete normal decode/math after the alpha decision, keeping
    # t1/t2, c_b0 and normal calculations together. c_b0 is also used by alpha.
    normal_pre=cut('    // Unpack octahedral normal','    RawView rv_A_ac0')
    normal_post=cut('    float  c_20_w','    float a_640_628')
    cb='    float4 c_b0     = asfloat(cbv_load4(rv_C_0, 176u));\n'
    if normal_post.count(cb)!=1: raise ValueError('Missing alpha constant')
    normal_post=normal_post.replace(cb,'')
    s=exact(s,'    float a_640_628',cb+'    float a_640_628')
    s=exact(s,'    // Compute quad normal derivatives', '    // Reject a fully dead quad before normal calculations; surviving quads keep all lanes.\n    if (!quad_any(alive && !IsHelperLane())) {\n        discard;\n        return stage_output;\n    }\n\n'+normal_pre+normal_post+'    // Compute quad normal derivatives')
    s=exact(s,'    float3 dNdx =',velocity+roughness+tint+'    float3 dNdx =')
    return s

TRANSFORMS={'shadow-exact-combo-v3':lambda text: shadow_control(specialize(text)), 'shadow-bitplane-v1':specialize,'shadow-control-v2':shadow_control,'foliage-late-v1':foliage_late}

def build(variant):
    if os.name!='nt': raise RuntimeError('Shader candidate compilation requires Windows DXC.')
    shader,source_hash,profile=VARIANTS[variant]
    target=RUNTIME/'forge'/'variants'/variant
    meta=RUNTIME/'forge'/'manifests'/(variant+'.json')
    source=ROOT/'engine'/'shaders'/'replace'
    if not source.is_dir(): raise RuntimeError('Full VOID engine shader source missing.')
    if target.exists():
        old=target/'void-variant.json'
        if not meta.exists() and old.is_file():
            meta.parent.mkdir(parents=True,exist_ok=True)
            old.replace(meta)
        print(variant+': already built; retaining existing variant. Launcher verifies both heap binaries and stock hashes.')
        return
    raw=(source/(shader+'.hlsl')).read_bytes().replace(b'\r\n',b'\n')
    if blob(raw)!=source_hash: raise RuntimeError('Pinned source mismatch: '+shader)
    headers={p.relative_to(source).as_posix():p.read_bytes() for p in source.rglob('*') if p.is_file() and p.suffix in ('.hlsli','.h')}
    text=TRANSFORMS[variant](raw.decode('utf-8')); dxc=compiler()
    target.parent.mkdir(parents=True,exist_ok=True);meta.parent.mkdir(parents=True,exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='forge-build-',dir=target.parent) as temp:
        stage=Path(temp)/'shaders'; shutil.copytree(STOCK,stage)
        include=Path(temp)/'include';include.mkdir()
        for name,content in headers.items():
            dest=include/name
            if not dest.resolve().is_relative_to(include.resolve()): raise RuntimeError('Unsafe include path')
            dest.parent.mkdir(parents=True,exist_ok=True);dest.write_bytes(content)
        candidate=Path(temp)/(shader+'.hlsl');candidate.write_text(text,encoding='utf-8')
        records=[]
        for heap,folder in [(1000000,stage),(2097152,stage/'heap-2097152')]:
            dest=folder/(shader+'.dxil'); old=sha(dest)
            args=[dxc,'-nologo','-T',profile,'-E','main','-HV','2021','-O3','-Qstrip_reflect','-Qstrip_debug','-Gis','-DLARP_DISABLE_RT_POSITION_TELEMETRY',f'-DLARP_VIEW_HEAP_SIZE={heap}u','-I',str(include),str(candidate),'-Fo',str(dest)]
            subprocess.run(args,check=True)
            if dest.read_bytes()[:4]!=b'DXBC': raise RuntimeError('Invalid candidate container')
            records.append({'heap':heap,'original':old,'candidate':sha(dest)})
        if all(r['original']==r['candidate'] for r in records):
            print(variant+': compiler produced identical binaries; not installed.')
            return
        manifest={'id':variant,'shader':shader,'source_commit':COMMIT,'records':records,'status':'experimental, not visually validated'}
        tmpmeta=Path(temp)/'manifest.json';tmpmeta.write_text(json.dumps(manifest,indent=2),encoding='utf-8')
        stage.rename(target)
        try: tmpmeta.replace(meta)
        except OSError:
            shutil.rmtree(target);raise
    print(variant+': installed. Stock shaders unchanged.')

if __name__=='__main__':
    failed=False
    names=sys.argv[1:] or ['shadow-control-v2','foliage-late-v1']
    for name in names:
        try: build(name)
        except (OSError,ValueError,RuntimeError,KeyError,subprocess.CalledProcessError) as e:
            print('Forge variant '+name+': '+str(e),file=sys.stderr);failed=True
    sys.exit(int(failed))
