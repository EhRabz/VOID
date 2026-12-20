"""VOID 6.5: isolated, source-pinned clustered lighting experiment.

Each pixel iterates its own ordered list rather than all lights in the wave.
The shader body remains unchanged. Non-uniform descriptor indexing is required
because neighboring lanes can now be evaluating different light records.
"""
import hashlib
import shutil
import subprocess
import tempfile
from pathlib import Path
import render51

HEADER = 'deferred_lighting_common.hlsli'
NAMES = ('1cd9bc634417a981.pixel', '78a7a69c077ecfdc.pixel')
SOURCE = 'fbe4e1a9b3cb08b90ceeb56879caad905a39b84c8972c8b420a1ed0dda816974'
RANGE = '''            uint w_lo = WaveActiveMin(my_lo);
            uint w_hi = WaveActiveMax(my_hi);

            if (w_lo <= w_hi) {'''
LOOP = '''                for (uint w = w_lo; w <= w_hi; ++w) {
                    uint lane_mask = (w >= my_lo && w <= my_hi)
                        ? tex_grid.Load(int4(gx, gy, w + 1u, 0)).x
                        : 0u;
                    uint wave_mask = WaveActiveBitOr(lane_mask);
                    while (wave_mask != 0u) {
                        uint bit   = firstbitlow(wave_mask);
                        uint bit_m = 1u << bit;
                        wave_mask ^= bit_m;
                        if ((lane_mask & bit_m) == 0u) continue;'''
LOCAL_LOOP = '''                [loop] for (uint w = my_lo; w <= my_hi; ++w) {
                    uint lane_mask = tex_grid.Load(int4(gx, gy, w + 1u, 0)).x;
                    [loop] while (lane_mask != 0u) {
                        uint bit = firstbitlow(lane_mask);
                        lane_mask &= lane_mask - 1u;'''
WRAPPERS = {
    '1cd9bc634417a981.pixel.hlsl': '73977c047ca0833bc287f2998c6895233e770d201b7ecef6104f5a68d3acf23e',
    '78a7a69c077ecfdc.pixel.hlsl': 'f75b0db8df287e491bb7d07aa84dfd1b3689ba720f61053c302b509953ad0847',
    'view_heap_layout.hlsli': 'c6f7e5c4d84a0a8723dbf1845b321b15285c8ebb00e7b54bc72bb85cab8d44cc',
}
FILTER = """                    float sk = tex_sh.Load(c_k).x;
                    if (abs(dk - g_d) < d_tol) {"""
FILTER_LOCAL = """                    if (abs(dk - g_d) < d_tol) {
                        float sk = tex_sh.Load(c_k).x;"""
BINDLESS = 'return ResourceDescriptorHeap[min(slot, TITLE_LIMIT)];'


def specialize(source):
    if hashlib.sha256(source.encode()).hexdigest() != SOURCE:
        raise ValueError("Deferred lighting source changed; review the rewrite invariant")
    if source.count(RANGE) != 1 or source.count(LOOP) != 1 or source.count(BINDLESS) != 2 or source.count(FILTER) != 1:
        raise ValueError("Unexpected clustered lighting control flow")
    return (source.replace(RANGE, '            if (my_lo <= my_hi) {')
            .replace(LOOP, LOCAL_LOOP)
            .replace(FILTER, FILTER_LOCAL)
            .replace(BINDLESS, 'return ResourceDescriptorHeap[NonUniformResourceIndex(min(slot, TITLE_LIMIT))];'))


def build(engine, work, binary, env):
    base = engine/'shaders'/'replace'
    target = binary/'void65'
    for filename, expected in WRAPPERS.items():
        if hashlib.sha256((base/filename).read_text(encoding='utf-8').encode()).hexdigest() != expected:
            raise ValueError('Unexpected lighting interface file: '+filename)
    source = specialize((base/HEADER).read_text(encoding='utf-8'))
    with tempfile.TemporaryDirectory(dir=work) as scratch:
        tmp = Path(scratch)
        stage = tmp/'void65'
        shutil.copytree(binary/'shader-replace', stage)
        # Never leave a higher-priority stock binary under the candidate tree.
        # Current stock has just the two normal heap variants for these hashes.
        for name in NAMES:
            allowed = {stage/sub/(name+'.dxil') for sub,_ in render51.HEAPS}
            if any(p not in allowed for p in stage.rglob(name+'.dxil')):
                raise ValueError('Unexpected lighting driver/SM sidecar: '+name)
        (tmp/HEADER).write_text(source, encoding='utf-8', newline='\n')
        shutil.copyfile(base/'view_heap_layout.hlsli', tmp/'view_heap_layout.hlsli')
        for name in NAMES:
            src = tmp/(name+'.hlsl')
            shutil.copyfile(base/src.name, src)
            for sub, heap in render51.HEAPS:
                out = stage/sub/(name+'.dxil')
                original = out.read_bytes()
                out.unlink()
                subprocess.run([env['DXC'], '-nologo', '-T', 'ps_6_6', '-E', 'main',
                                '-HV', '2021', '-O3', '-Gis', '-Qstrip_reflect', '-Qstrip_debug',
                                '-DLARP_DISABLE_RT_POSITION_TELEMETRY',
                                '-DLARP_VIEW_HEAP_SIZE='+str(heap)+'u', str(src), '-Fo', str(out)],
                               env=env, check=True)
                blob = out.read_bytes()
                if not blob.startswith(b'DXBC') or blob == original:
                    raise ValueError('No distinct DXIL for '+name+' heap '+str(heap))
        digest = render51.identity(stage)
        old = tmp/'old'
        if target.exists():
            target.rename(old)
        try:
            stage.rename(target)
        except OSError:
            if old.exists():
                old.rename(target)
            raise
        return digest
