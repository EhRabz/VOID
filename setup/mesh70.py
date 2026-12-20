"""Build a separate V70 shader tree from VOID's existing shader sources."""
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory
import render51

TARGETS = ('89a622617919c92a.mesh','adc5c689b0552cc2.mesh')

def specialize(source):
    # Prim and vertex output lanes share an index only for some packed slots.
    # Preserve the two paths for unequal indices (including different packing ratios).
    def edit(a,b):
        nonlocal source
        if source.count(a)!=1:
            raise ValueError('Unexpected foliage source around '+a[:50])
        source=source.replace(a,b)
    edit('    if (tid < outP)\n    {\n        uint  subP',
         '''    // Only remember the immutable descriptor in the current lane.
    uint priorSlot70 = 0xffffffffu;
    uint2 priorPair70 = uint2(0u,0u);
    uint2 priorDesc70 = uint2(0u,0u);
    if (tid < outP)
    {
        uint  subP''')
    edit('            mDescP = meshletBuf.buf.Load2(safe_addr(meshletBuf.base, 12u + (wpP.y << 4)));',
         '''            mDescP = meshletBuf.buf.Load2(safe_addr(meshletBuf.base, 12u + (wpP.y << 4)));
            priorSlot70 = subP;
            priorPair70 = wpP;
            priorDesc70 = mDescP;''')
    edit('    if (packShift != 0u)\n    {\n        wpV   = resolve_foliage_slot',
         '''    [branch] if (subV == priorSlot70)
    {
        wpV = priorPair70;
        mDesc = priorDesc70;
    }
    else if (packShift != 0u)
    {
        wpV   = resolve_foliage_slot''')
    return source

def build(engine,work,binary,env):
    base=engine/'shaders'/'replace'
    target=binary/'void70'
    with TemporaryDirectory(dir=work) as directory:
        tmp=Path(directory)
        staged=tmp/'void70'
        shutil.copytree(binary/'shader-replace',staged)
        for include in base.glob('*.hlsli'):
            shutil.copyfile(include,tmp/include.name)
        common=tmp/'foliage_mesh_common.hlsli'
        common.write_text(specialize(common.read_text(encoding='utf-8')),encoding='utf-8',newline='\n')
        for name in TARGETS:
            src=tmp/(name+'.hlsl')
            shutil.copyfile(base/src.name,src)
            for sub,heap in render51.HEAPS:
                path=staged/sub/(name+'.dxil')
                previous=path.read_bytes()
                path.unlink()
                subprocess.run([env['DXC'],'-nologo','-T','ms_6_6','-E','main','-HV','2021',
                    '-O3','-Qstrip_reflect','-Qstrip_debug','-Gis','-DLARP_DISABLE_RT_POSITION_TELEMETRY',
                    '-DLARP_VIEW_HEAP_SIZE='+str(heap)+'u',str(src),'-Fo',str(path)],env=env,check=True)
                blob=path.read_bytes()
                if not blob.startswith(b'DXBC') or len(blob)<32 or blob==previous:
                    raise ValueError('Invalid or unchanged V70 shader '+str(path))
        signature=render51.identity(staged)
        backup=tmp/'old'
        if target.exists(): target.rename(backup)
        try:
            staged.rename(target)
        except OSError:
            if backup.exists(): backup.rename(target)
            raise
        return signature
