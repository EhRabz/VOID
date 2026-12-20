"""Build the AY shader tree without changing any of T's files."""
from pathlib import Path
import hashlib
import os
import runpy
import shutil
import subprocess
import sys
import tempfile

import shader_build

NAMES = ('191ecaed66eea3b1.compute', 'adc5c689b0552cc2.mesh', '89a622617919c92a.mesh',
         'd9fcb8a4425fc59b.pixel', '43fc2af1f70920f1.pixel', '64ea0f3428db6a24.pixel',
         '6539386abadf88c7.pixel')
PROFILE = {'compute': 'cs_6_6', 'mesh': 'ms_6_6', 'pixel': 'ps_6_6'}
HEAPS = (('', 1000000), ('heap-2097152', 2097152))


def identity(folder):
    # Stable path order, an unambiguous separator, then a fixed-size digest.
    h = hashlib.sha256()
    for name in sorted(p.relative_to(folder).as_posix() for p in folder.rglob('*') if p.is_file()):
        h.update(name.encode('utf-8') + b'\0')
        h.update(bytes.fromhex(shader_build.digest(folder / name)))
    return h.hexdigest()


def sources(engine, generated):
    base = engine/'shaders'/'replace'
    custom = engine/'shaders'/'void51'
    generated.mkdir(parents=True, exist_ok=True)
    for p in [base/'view_heap_layout.hlsli', *custom.glob('*.hlsli'), *custom.glob('*.hlsl')]:
        shutil.copyfile(p, generated/p.name)
    flow = runpy.run_path(str(custom/'shadow_flow.py'))
    shadow = NAMES[0] + '.hlsl'
    text = (base/shadow).read_text(encoding='utf-8')
    lowered = flow['lower'](text)
    (generated/shadow).write_text(lowered, encoding='utf-8', newline='\n')
    print('AY structured cascade branches:', lowered.count('// structured fallthrough'), flush=True)


def build(engine, work, binary, env):
    stock = binary/'shader-replace'
    target = binary/'void51'
    gen = work/'void51-hlsl'
    sources(engine, gen)
    if not (stock/'heap-2097152').is_dir():
        raise RuntimeError('Missing stock shader tree')
    with tempfile.TemporaryDirectory(dir=work) as tmp:
        stage = Path(tmp)/'void51'
        shutil.copytree(stock, stage)
        for name in NAMES:
            src = gen/(name+'.hlsl')
            for sub, heap in HEAPS:
                output = stage/sub/(name+'.dxil')
                if not output.is_file():
                    raise RuntimeError('No corresponding baseline shader for '+str(output))
                args = ['-nologo', '-T', PROFILE[name.split('.')[1]], '-E', 'main', '-HV', '2021',
                        '-O3', '-Qstrip_reflect', '-Qstrip_debug', '-Gis',
                        '-DLARP_DISABLE_RT_POSITION_TELEMETRY', '-DLARP_VIEW_HEAP_SIZE='+str(heap)+'u',
                        str(src), '-Fo', str(output)]
                subprocess.run([sys.executable, env['VOID_DXC_WRAPPER'], env['DXC'], *args],
                               env=env, check=True)
                if output.read_bytes()[:4] != b'DXBC':
                    raise RuntimeError('Invalid shader container '+str(output))
        # Do not leave obsolete variants after a rebuild. The old directory is
        # restored if installation fails. Build preflight requires a stopped game.
        old = Path(tmp)/'previous'
        if target.exists():
            target.rename(old)
        try:
            stage.rename(target)
        except BaseException:
            if old.exists():
                old.rename(target)
            raise
    return identity(target)

# 6.2's independent shadow experiment. Keep the existing driver-specific
# -Od files and their selection logic intact. Only change the two -O3 files.
def shadow62_source(text):
    if hashlib.sha256(text.encode()).hexdigest() != '7a3849943b64cda4902276e3b06ddcfa167cf83a5f8be9a9ee119155ee9d80cf':
        raise ValueError('Unexpected tiled shadow source')
    start = text.index('        uint group = group_id.x + ud[1].w;')
    end = text.index('        s87 = (tile &', start)
    block = text[start:end]
    if block.count('uint tile = typed_rw_x(') != 1:
        raise ValueError('Unexpected tile fetch')
    block = block.replace('uint tile = typed_rw_x(', 'tile = typed_rw_x(')
    return (text[:start] + '        uint tile = 0u;\n'
            '        // The list base and tile index are uniform throughout the group.\n'
            '        if (WaveIsFirstLane()) {\n'
            + ''.join('    '+line for line in block.splitlines(keepends=True))
            + '        }\n        tile = WaveReadLaneFirst(tile);\n' + text[end:])


def build62(engine, work, binary, env):
    base = engine/'shaders'/'replace'
    name = NAMES[0]
    code = shadow62_source((base/(name+'.hlsl')).read_text(encoding='utf-8'))
    target = binary/'void62'
    with tempfile.TemporaryDirectory(dir=work) as scratch:
        tmp = Path(scratch)
        stage = tmp/'void62'
        shutil.copytree(binary/'shader-replace',stage)
        source = tmp/(name+'.hlsl')
        source.write_text(code, encoding='utf-8', newline='\n')
        shutil.copyfile(base/'view_heap_layout.hlsli',tmp/'view_heap_layout.hlsli')
        for sub,heap in HEAPS:
            out = stage/sub/(name+'.dxil')
            original = out.read_bytes()
            out.unlink()
            subprocess.run([env['DXC'],'-nologo','-T','cs_6_6','-E','main','-HV','2021',
                '-O3','-Qstrip_reflect','-Qstrip_debug','-Gis','-DLARP_DISABLE_RT_POSITION_TELEMETRY',
                '-DLARP_VIEW_HEAP_SIZE='+str(heap)+'u',str(source),'-Fo',str(out)],env=env,check=True)
            blob = out.read_bytes()
            if not blob.startswith(b'DXBC') or blob==original:
                raise ValueError('No distinct shadow binary for heap '+str(heap))
        digest = identity(stage)
        previous=tmp/'old'
        if target.exists():
            target.rename(previous)
        try:
            stage.rename(target)
        except OSError:
            if previous.exists():
                previous.rename(target)
            raise
        return digest
