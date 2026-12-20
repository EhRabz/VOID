"""Reconstruct single-entry regions of the stock cascaded shadow program."""
import hashlib
import re
import shutil
import tempfile
from pathlib import Path
import render51
import shaders66
from shaders67 import NAME, PIN

def regions(lines):
    # Forward-only EXEC emulation. A dead lane can only resume at a
    # preexisting jump target. Never guard an exchange or a barrier.
    writes = {}
    joins = {}
    starts = []
    stops = []
    for i,line in enumerate(lines):
        for flag in re.findall(r'\b(j_[0-9a-f]+) = ',line):
            if line.startswith('        '):
                writes.setdefault(flag,[]).append(i)
        if line.startswith('    live = live || '):
            joins[i] = line.split('|| ')[1].split(';')[0]
        if line == '    if (live) {':
            starts.append(i)
        if line.startswith(('    bool any','    bool mark')):
            stops.append(i)
    spans=[]
    for a in starts:
        b=next((s for s in stops if s>a),None)
        if b is None: continue
        for i,flag in joins.items():
            if a<i<b and min(writes.get(flag,[-1]))<a:
                b=i
                break
        while lines[b-1].strip().startswith('//') or not lines[b-1].strip():
            b-=1
        if b-a<45 or sum(a<=i<b for i in starts)<3: continue
        if any(x<a<y<b or (x<=a and b<=y and b-a>0.8*(y-x)) for x,y in spans): continue
        if sum(x<=a<y for x,y in spans)>=4: continue
        spans.append((a,b))
    return spans

def specialize(text):
    if hashlib.sha256(text.encode()).hexdigest()!=PIN:
        raise ValueError('Unexpected shadow source')
    lines=text.splitlines()
    spans=regions(lines)
    if not spans: raise ValueError('No eligible shadow regions')
    result=[]
    for i,line in enumerate(lines):
        for a,b in spans:
            if i==b: result.append('    } // VOID68 region')
        if any(i==a for a,b in spans):
            line='    [branch] if (live) { // VOID68 region'
            result.append(line)
            line='    {'
        result.append(line)
    return '\n'.join(result)+'\n'

def build(engine, work, binary, env, lighting):
    base = engine/'shaders'/'replace'
    stock = binary/'void65'
    if not lighting or render51.identity(stock) != lighting:
        raise ValueError('V65L baseline missing')
    code = specialize((base/(NAME+'.hlsl')).read_text(encoding='utf-8'))
    target = binary/'void68'
    with tempfile.TemporaryDirectory(dir=work) as scratch:
        tmp = Path(scratch)
        stage = tmp/'void68'
        shutil.copytree(stock,stage)
        header = tmp/'view_heap_layout.hlsli'
        shutil.copyfile(base/header.name,header)
        # Retain the stock -Od sidecars for Blackwell drivers that require them.
        for name,source_text,profile in [(NAME,code,'cs_6_6')]:
            source = tmp/(name+'.hlsl')
            source.write_text(source_text,encoding='utf-8',newline='\n')
            for sub,heap in render51.HEAPS:
                out = stage/sub/(name+'.dxil')
                original = out.read_bytes()
                out.unlink()
                shaders66.compile_one(env,source,out,heap,profile,[header,source])
                if not out.read_bytes().startswith(b'DXBC') or out.read_bytes()==original:
                    raise ValueError('No distinct V68 binary: '+name)
        digest=render51.identity(stage)
        old=tmp/'previous'
        if target.exists(): target.rename(old)
        try: stage.rename(target)
        except OSError:
            if old.exists(): old.rename(target)
            raise
        return digest
