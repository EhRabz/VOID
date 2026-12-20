"""Source-pinned ray candidate gating and lighting fetch reduction.

The ray query itself is unchanged: same flags, masks, candidate order, cap,
commit and abort. Only the candidate data requested on each path changes.
"""
import hashlib
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import textwrap

import lighting65
import render51

RAY_HEADER = 'trace_shadow_rays.hlsli'
RAY_SOURCE = '88fc57053082b8f6329bac817f787e86c52a515fce1626c082dea35c99409d31'
RAYS = {
    '002e93a6cc2aa355.compute': 'dbdd0bf07ea8ef9c2cc3f402a22e82a909c85423b050af68b1f01f73a9834ca5',
    '07c93bfb77fecebb.compute': '7c9d21d55732263d94afc462e7ebfdb5ee8f885f2a0798bf4971690af4497d99',
    '0e64f14fae060d04.compute': '055b6a8e3c34a946cdc4e61de35cef4933d0d5d2bad7ab70c19922e1c4baf11f',
    '96ccb14ef981fd85.compute': '8eb8cef9acf2e18923ba102fb6ebf039ee4240d44aea40514aef8717a493d19c',
    'dbdbf36298727135.compute': '2af571bd98b56303bb683c2af6a217dbeb2279b441a2ed5167780c0be9b91e51',
}
IBL_OLD = '''    float3 ibl_spec_raw  = has_sheen ? tex_640.SampleLevel(s4, uv_scr, 0.0f).xyz : tex_720.SampleLevel(s4, uv_scr, 0.0f).xyz;
    float3 ibl_sheen_raw = has_sheen ? tex_720.SampleLevel(s4, uv_scr, 0.0f).xyz : tex_640.SampleLevel(s4, uv_scr, 0.0f).xyz;'''
IBL_NEW = '''    float3 ibl_640 = tex_640.SampleLevel(s4, uv_scr, 0.0f).xyz;
    float3 ibl_720 = tex_720.SampleLevel(s4, uv_scr, 0.0f).xyz;
    float3 ibl_spec_raw  = has_sheen ? ibl_640 : ibl_720;
    float3 ibl_sheen_raw = has_sheen ? ibl_720 : ibl_640;'''
# Alpha body includes precisely the existing texture, interpolation and
# threshold calculations. These two data fields are dead after the decision.
ALPHA_START = '                uint _11798 = c.primitive;'
ALPHA_END = '                _12607 = (0u != _12602) ? 4294967295u : 0u;'
GATE = '''// 0 = reject, 1 = alpha test, 0xffffffff = commit. All outputs initialized.
uint shadow_rays_gate(ShadowRaysCandidate c, ShadowRaysPass p, uint kind, float bound,
                      out uint record_base, out uint record_flags, out uint records_shift, out float threshold)
{
    record_base = ((c.contribution & 16383u) + c.geometry) * 116u;
    record_flags = 0u;
    records_shift = 0u;
    threshold = 0.0f;
    uint subtype = ((c.contribution & 16777215u) >> 20u) & 15u;
    uint instance_bits = c.instance_id & 16777215u;
    uint owner = (((instance_bits >> 7u) & 131071u) << 4u) | subtype;
    bool match_a = (p.key53 & 2147483647u) == owner;
    bool match_b = p.key52 == (((instance_bits & 127u) << 21u) | owner);
    // Owner rejection needs no material record.
    if ((match_a || match_b) && (((p.key53 >> 31u) != 0u) || ((kind == 254u) && (bound < c.t))))
        return 0u;
    ByteAddressBuffer records = heap_srv_raw(p.records);
    records_shift = shadow_rays_view_shift(p.records);
    record_flags = records.Load<uint>(shadow_rays_shift_off(records_shift, (min(record_base, 2147483584u) >> 2u) * 4));
    if ((record_flags & 245760u) != 0u)
        return 0u;
    threshold = asfloat(records.Load<uint>(shadow_rays_shift_off(records_shift, (min(record_base + 84u, 2147483584u) >> 2u) * 4)));
    // Preserve the original ordered comparison, including NaN and signed zero.
    return (0.0f < threshold) ? 1u : 4294967295u;
}

uint shadow_rays_alpha(ShadowRaysCandidate c, ShadowRaysPass p, SamplerState s0,
                       uint _11682, uint _11689, uint records_shift, float _r84)
{
    ByteAddressBuffer records = heap_srv_raw(p.records);
    const uint _11559 = 0u;
    const uint _11560 = 0u;
'''
WRAPPER = '''    return (0u != _12602) ? 4294967295u : 0u;
}

uint shadow_rays_body_at(ShadowRaysCandidate c, ShadowRaysPass p, SamplerState s0, uint kind, float bound)
{
    uint record_base, record_flags, records_shift;
    float threshold;
    uint decision = shadow_rays_gate(c, p, kind, bound, record_base, record_flags, records_shift, threshold);
    if (decision == 1u)
        return shadow_rays_alpha(c, p, s0, record_base, record_flags, records_shift, threshold);
    return decision;
}

'''
QUERY_OLD = '''        ShadowRaysCandidate c;
        c.t = q.CandidateTriangleRayT();
        float2 b = q.CandidateTriangleBarycentrics();
        c.i = b.x;
        c.j = b.y;
        c.contribution = q.CandidateInstanceContributionToHitGroupIndex();
        c.geometry = q.CandidateGeometryIndex();
        c.instance_id = q.CandidateInstanceID();
        c.primitive = q.CandidatePrimitiveIndex();
        // J (0x4224): v65 == -1 commits; the commit ends the lane's walk.
        if (shadow_rays_body_at(c, p, s0, kind, bound) == 4294967295u)'''
QUERY_NEW = '''        ShadowRaysCandidate c = (ShadowRaysCandidate)0;
        if (kind == 254u) c.t = q.CandidateTriangleRayT();
        c.contribution = q.CandidateInstanceContributionToHitGroupIndex();
        c.geometry = q.CandidateGeometryIndex();
        c.instance_id = q.CandidateInstanceID();
        uint record_base, record_flags, records_shift;
        float threshold;
        uint decision = shadow_rays_gate(c, p, kind, bound, record_base, record_flags, records_shift, threshold);
        // Only material alpha testing needs triangle barycentrics and primitive index.
        [branch] if (decision == 1u)
        {
            if (kind != 254u) c.t = q.CandidateTriangleRayT();
            float2 b = q.CandidateTriangleBarycentrics();
            c.i = b.x;
            c.j = b.y;
            c.primitive = q.CandidatePrimitiveIndex();
            decision = shadow_rays_alpha(c, p, s0, record_base, record_flags, records_shift, threshold);
        }
        // J (0x4224): v65 == -1 commits; the commit ends the lane's walk.
        if (decision == 4294967295u)'''

def replace_once(s, old, new):
    if s.count(old) != 1:
        raise ValueError('Unexpected shader source shape: '+old[:80])
    return s.replace(old,new)

def pinned(base,name,digest):
    s=(base/name).read_text(encoding='utf-8')
    if hashlib.sha256(s.encode()).hexdigest()!=digest:
        raise ValueError('Shader source differs from reviewed version: '+name)
    return s

def ray_source(source):
    if hashlib.sha256(source.encode()).hexdigest() != RAY_SOURCE:
        raise ValueError('Ray source changed; review before rebuilding')
    start=source.index('uint shadow_rays_body_at(')
    stop=source.index('// The body of a walk entered with hit kind 0',start)
    a=source.index(ALPHA_START,start)
    b=source.index(ALPHA_END,a)
    if not start<a<b<stop:
        raise ValueError('Unexpected alpha path')
    body=textwrap.dedent(source[a:b])
    # Keep all calculations, including the second alpha test, in original
    # order. Dead bookkeeping is left for DXC to remove.
    body=textwrap.indent(body,'    ')
    s=source[:start]+GATE+body+WRAPPER+source[stop:]
    return replace_once(s,QUERY_OLD,QUERY_NEW)

def lighting_source(source):
    return replace_once(lighting65.specialize(source),IBL_OLD,IBL_NEW)

def compile_one(env,src,out,heap,profile,headers):
    args=['-nologo','-T',profile,'-E','main','-HV','2021','-O3','-Gis',
          '-Qstrip_reflect','-Qstrip_debug','-DLARP_DISABLE_RT_POSITION_TELEMETRY',
          '-DLARP_VIEW_HEAP_SIZE='+str(heap)+'u',str(src),'-Fo',str(out)]
    run_env=env.copy()
    cmd=[env['DXC'],*args]
    # Existing compile cache keys include the generated header bytes (not
    # just the unchanged HLSL entry point). Prevent stock/candidate collisions.
    if 'VOID_DXC_WRAPPER' in env and 'VOID_SHADER_INPUTS' in env:
        key=hashlib.sha256(env['VOID_SHADER_INPUTS'].encode())
        for h in headers:
            key.update(h.name.encode()+b'\0'+h.read_bytes())
        run_env['VOID_SHADER_INPUTS']=key.hexdigest()
        cmd=[sys.executable,env['VOID_DXC_WRAPPER'],*cmd]
    subprocess.run(cmd,env=run_env,check=True)

def build(engine,work,binary,env,lighting_digest):
    base=engine/'shaders'/'replace'
    lighting=binary/'void65'
    if not lighting_digest or render51.identity(lighting)!=lighting_digest:
        raise ValueError('V65L baseline not available')
    target=binary/'void66'
    ray=ray_source(pinned(base,RAY_HEADER,RAY_SOURCE))
    light=lighting_source(pinned(base,lighting65.HEADER,lighting65.SOURCE))
    for filename,digest in lighting65.WRAPPERS.items():
        pinned(base,filename,digest)
    for entry,digest in RAYS.items():
        pinned(base,entry+'.hlsl',digest)
    with tempfile.TemporaryDirectory(dir=work) as d:
        tmp=Path(d)
        stage=tmp/'void66'
        shutil.copytree(lighting,stage)
        (tmp/RAY_HEADER).write_text(ray,encoding='utf-8',newline='\n')
        (tmp/lighting65.HEADER).write_text(light,encoding='utf-8',newline='\n')
        shutil.copyfile(base/'view_heap_layout.hlsli',tmp/'view_heap_layout.hlsli')
        # Standard PBR shader is already optimized by V65L; only the sheen
        # variant uses the swapped pair of IBL textures.
        entries=[(name,'cs_6_6',RAY_HEADER) for name in RAYS]+[
            (lighting65.NAMES[1],'ps_6_6',lighting65.HEADER)]
        for name,profile,header in entries:
            allowed={stage/sub/(name+'.dxil') for sub,_ in render51.HEAPS}
            if any(p not in allowed for p in stage.rglob(name+'.dxil')):
                raise ValueError('Unexpected higher-priority driver/SM sidecar: '+name)
            src=tmp/(name+'.hlsl')
            shutil.copyfile(base/src.name,src)
            for sub,heap in render51.HEAPS:
                dest=stage/sub/(name+'.dxil')
                original=dest.read_bytes()
                dest.unlink()
                compile_one(env,src,dest,heap,profile,[tmp/header,tmp/'view_heap_layout.hlsli'])
                data=dest.read_bytes()
                if not data.startswith(b'DXBC'):
                    raise ValueError('Invalid shader output: '+name)
                # DXC may already have deduplicated IBL fetches. Accept a byte-
                # identical sheen binary; never pretend that changed. Require
                # a distinct ray binary in every active variant.
                if profile=='cs_6_6' and data==original:
                    raise ValueError('Ray candidate compiled identically: '+name)
        digest=render51.identity(stage)
        old=tmp/'old'
        if target.exists():
            target.rename(old)
        try:
            stage.rename(target)
        except OSError:
            if old.exists():
                old.rename(target)
            raise
        return digest
