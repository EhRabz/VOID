"""V65L plus a source-pinned tiled shadow wave32 exchange experiment."""
import hashlib
from pathlib import Path
import shutil
import tempfile
import render51
import shaders66

NAME = '191ecaed66eea3b1.compute'
FOLIAGE = 'd9fcb8a4425fc59b.pixel'
FOLIAGE_PIN = '3193bfe5511ee7d3d83aed9a8371d113f831bbf02de92f6d4b6c4a9ae676ca22'
PIN = '7a3849943b64cda4902276e3b06ddcfa167cf83a5f8be9a9ee119155ee9d80cf'

def specialize(text):
    if hashlib.sha256(text.encode()).hexdigest() != PIN:
        raise ValueError('Unexpected tiled cascades source')
    # Two writes per 64-lane console wave, each by a separate 32-lane host
    # wave. Every slot receives 0 or 1, so the clearing barrier is redundant.
    # The existing shader already assumes contiguous x-fastest host waves.
    replace = shaders66.replace_once
    text = replace(text, 'groupshared uint wave_flags[8];', 'groupshared uint wave_flags[16];')
    text = replace(text, '\n[numthreads(256, 1, 1)]', '\n[WaveSize(32)]\n[numthreads(256, 1, 1)]')
    text = replace(text, '    if (gi < 8u) wave_flags[gi] = 0u;\n    GroupMemoryBarrierWithGroupSync();', '    // Every exchange slot is overwritten by its wave leader.')
    for i in range(2):
        text = replace(text, f'    if (any{i} && WaveIsFirstLane()) wave_flags[{i}u * 4u + (gi >> 6u)] = 1u;',
                       f'    if (WaveIsFirstLane()) wave_flags[{i}u * 8u + (gi >> 5u)] = any{i} ? 1u : 0u;')
        text = replace(text, f'    bool wave_any{i} = wave_flags[{i}u * 4u + (gi >> 6u)] != 0u;',
                       f'    uint wave_pair{i} = {i}u * 8u + ((gi >> 6u) << 1u);\n'
                       f'    bool wave_any{i} = (wave_flags[wave_pair{i}] | wave_flags[wave_pair{i} + 1u]) != 0u;')
    return text

def foliage_source(text):
    if hashlib.sha256(text.encode()).hexdigest() != FOLIAGE_PIN:
        raise ValueError('Unexpected foliage pixel source')
    # Preserve implicit derivatives for every surviving quad. Do not discard
    # individual lanes before the original normal derivative calculation.
    start=text.index('    float a_640_628 = ')
    stop=text.index('    // Compute quad normal derivatives',start)
    alpha=text[start:stop]
    text=text[:start]+text[stop:]
    cbv='    float4 c_b0     = asfloat(cbv_load4(rv_C_0, 176u));\n'
    old='    float4 tex0_xyzw = tex0_res.Sample(s82, stage_input.tc5);\n'
    text=shaders66.replace_once(text,cbv,'')
    text=shaders66.replace_once(text,old,'')
    first='    float2 tex2_xy   = tex2_res.Sample(s67, stage_input.tc5).xy;'
    text=shaders66.replace_once(text,first,old+cbv+alpha+
        '    // Only a completely rejected quad can skip the material reads.\n'
        '    if (!quad_any(alive && !IsHelperLane())) {\n'
        '        discard;\n        return stage_output;\n    }\n\n'+first)
    # Delay vertex normal unpacking and tangent conversion until after the
    # coverage decision. Keep the calculations themselves identical.
    start=text.index('    // Unpack octahedral normal')
    stop=text.index('    RawView rv_A_ac0',start)
    normal=text[start:stop]
    text=text[:start]+text[stop:]
    first='    float2 jitter  = asfloat(raw_load2(rv_B_80, 68u));'
    return shaders66.replace_once(text,first,normal+first)

def build(engine, work, binary, env, lighting):
    base = engine/'shaders'/'replace'
    stock = binary/'void65'
    if not lighting or render51.identity(stock) != lighting:
        raise ValueError('V65L baseline missing')
    code = specialize((base/(NAME+'.hlsl')).read_text(encoding='utf-8'))
    foliage=foliage_source((base/(FOLIAGE+'.hlsl')).read_text(encoding='utf-8'))
    target = binary/'void67'
    with tempfile.TemporaryDirectory(dir=work) as scratch:
        tmp = Path(scratch)
        stage = tmp/'void67'
        shutil.copytree(stock,stage)
        header = tmp/'view_heap_layout.hlsli'
        shutil.copyfile(base/header.name,header)
        # Retain the stock -Od sidecars for Blackwell drivers that require them.
        for name,source_text,profile in [(NAME,code,'cs_6_6'),(FOLIAGE,foliage,'ps_6_6')]:
            source = tmp/(name+'.hlsl')
            source.write_text(source_text,encoding='utf-8',newline='\n')
            for sub,heap in render51.HEAPS:
                out = stage/sub/(name+'.dxil')
                original = out.read_bytes()
                out.unlink()
                shaders66.compile_one(env,source,out,heap,profile,[header,source])
                if not out.read_bytes().startswith(b'DXBC') or out.read_bytes()==original:
                    raise ValueError('No distinct V67 binary: '+name)
        digest=render51.identity(stage)
        old=tmp/'previous'
        if target.exists(): target.rename(old)
        try: stage.rename(target)
        except OSError:
            if old.exists(): old.rename(target)
            raise
        return digest
