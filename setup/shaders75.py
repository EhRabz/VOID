"""V75: share the common cascade filter between the two material routes."""
import hashlib
import re
import shutil
import tempfile
from pathlib import Path
import render51
import shaders66
from shaders67 import NAME, PIN

def instructions(lines):
    return [line.split('//',1)[0].rstrip() for line in lines]

def paired_blocks(text):
    if hashlib.sha256(text.encode()).hexdigest()!=PIN:
        raise ValueError('V75 requires the reviewed cascade source')
    lines=text.splitlines()
    # Source spans are one-based 1154..2492 and 3750..5088.
    plain, other = map(instructions,(lines[1153:2492],lines[3749:5088]))
    # Rename only internal, forward branch labels. Both tails have private
    # exit flags. No exchange, wave vote, barrier or store moves into this span.
    labels={}
    for a,b in zip(plain,other,strict=True):
        x,y=[re.findall(r'live = live \|\| (j_\w+)',s) for s in (a,b)]
        if x or y:
            if len(x)!=1 or len(y)!=1: raise ValueError('Unmatched cascade join')
            labels[y[0]]=x[0]
    other=[re.sub(r'\bj_\w+',lambda m:labels.get(m[0],m[0]),s) for s in other]
    for block,exit_flag in [(plain,'j_046b4'),(other,'j_07d3c')]:
        joined='\n'.join(block)
        if re.search(r'Wave|Barrier|Interlocked|rwtex|wave_flags',joined):
            raise ValueError('Unexpected synchronization or output')
        if set(re.findall(r'(j_\w+) = j_',joined))-set(labels.values())!={exit_flag}:
            raise ValueError('Unreviewed branch out of shared section')
    return lines,plain,other

def merge(plain,other):
    # Coalesce adjacent route-specific assignments. All control-flow braces
    # must match, and any route-specific local variables stay block-scoped.
    result=[]
    i=0
    while i<len(plain):
        if plain[i]==other[i]:
            result.append(plain[i])
            i+=1
            continue
        start=i
        while i<len(plain) and plain[i]!=other[i]: i+=1
        result.append('        if (route75) {')
        for arm in (other,plain):
            if arm is plain: result.append('        } else {')
            for line in arm[start:i]:
                if line.count('{')!=line.count('}') or not line.startswith('        '):
                    raise ValueError('V75 would split a lexical scope')
                result.append('    '+line)
        result.append('        }')
    return result

def specialize(text):
    lines,a,b=paired_blocks(text)
    # j_046f4 is set only for the alternate material path. Move its
    # activation before the shared filter. Park it again across the first
    # tail, including its wave vote. Every lane still reaches both barriers.
    # A lane that jumped directly to j_07d3c stays parked until that join.
    return '\n'.join([
        *lines[:1153],
        '    bool route75 = j_046f4;',
        '    if (route75) { ex = m68 && !ex; scc = ex; live = ex; }',
        *merge(a,b),
        '    bool resume75 = route75 && live;',
        '    live = live && !route75;',
        *lines[2492:3744],
        '    if (live) { ex = m68 && !ex; scc = ex; j_07d78 = j_07d78 || !ex; }',
        '    live = resume75;',
        *lines[5088:],
    ])+'\n'

def build(engine,work,binary,env,variant="void75",transform=specialize):
    base=engine/'shaders'/'replace'
    code=transform((base/(NAME+'.hlsl')).read_text(encoding='utf-8'))
    with tempfile.TemporaryDirectory(dir=work) as scratch:
        tmp=Path(scratch)
        stage=tmp/variant
        header=tmp/'view_heap_layout.hlsli'
        shutil.copyfile(base/header.name,header)
        src=tmp/(NAME+'.hlsl')
        src.write_text(code,encoding='utf-8',newline='\n')
        for sub,heap in render51.HEAPS:
            out=stage/sub/(NAME+'.dxil')
            out.parent.mkdir(parents=True,exist_ok=True)
            shaders66.compile_one(env,src,out,heap,'cs_6_6',[header,src])
            original=(binary/'shader-replace'/sub/out.name).read_bytes()
            blob=out.read_bytes()
            if variant=='void76' and blob==(binary/'void75'/sub/out.name).read_bytes():
                raise ValueError('V76 produced identical DXIL to V75')
            if len(blob)<32 or not blob.startswith(b'DXBC') or blob==original:
                raise ValueError(variant+' missing or unchanged DXIL')
            print(f'{variant} cascade heap {heap}: {len(original)} -> {len(blob)} bytes')
        digest=render51.identity(stage)
        target=binary/variant
        old=tmp/'previous'
        if target.exists(): target.rename(old)
        try: stage.rename(target)
        except OSError:
            if old.exists(): old.rename(target)
            raise
        return digest
