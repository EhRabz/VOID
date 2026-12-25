"""Builds the native engine (native/) and puts it into bin/void-native.exe.

Two steps, because the second carries the first: the library the game's own program begins in with the tool that makes
that program (native/game), then the starter (native/apps/void-native), which holds both and is what the launcher runs.
"""
import hashlib, json, os, shutil, subprocess, sys, time
from pathlib import Path
import build_cache

ROOT=Path(__file__).resolve().parent.parent
NATIVE=ROOT/'native'
GAME=NATIVE/'game'
BIN=ROOT/'bin'/'void-native.exe'
MARKER=ROOT/'setup'/'native.json'
PARTS=('void_native.dll','void-native-make.exe')
# Of native/crates, and in the game library too.
SHARED=('darner-coop','darner-mp')
# Windows' own tools stop at 260 characters, and the C compiler is one of them.
LONGEST=250

def sha(p): return hashlib.sha256(p.read_bytes()).hexdigest()

def sources():
    return [p for p in sorted(NATIVE.rglob('*')) if p.is_file() and 'target' not in p.relative_to(NATIVE).parts]

def revision():
    h=hashlib.sha256(Path(__file__).read_bytes())
    h.update(json.loads((ROOT/'launcher'/'package.json').read_text(encoding='utf-8'))['version'].encode())
    for p in sources():
        h.update(p.relative_to(NATIVE).as_posix().encode()+b'\0')
        h.update(hashlib.sha256(p.read_bytes()).digest())
    return h.hexdigest()

def ready():
    """Whether bin holds the starter of exactly this source."""
    try: marker=json.loads(MARKER.read_text(encoding='utf-8'))
    except (OSError,ValueError): return False
    return BIN.is_file() and marker.get('binary')==sha(BIN) and marker.get('revision')==revision()

def check_paths():
    longest=max(sources(),key=lambda p:len(str(p)))
    if len(str(longest))>LONGEST:
        over=len(str(longest))-LONGEST
        raise RuntimeError(f'This folder has too long a path for the C compiler, by {over} characters. Move the VOID source to a shorter one, such as C:\\VOID, and build again.')

def cargo(folder,cache,packages,env,shared=()):
    env=dict(env,CARGO_TARGET_DIR=str(cache))
    # Its own scope and packages only: downloaded dependencies stay compiled.
    build_cache.refresh_workspace_cache(folder,env,'release',build_cache.workspace_packages(folder)+list(shared),revision(),'native')
    command=['cargo','build','--release','--locked']
    for package in packages: command+=['-p',package]
    subprocess.run(command,cwd=folder,env=env,check=True)
    return cache/'release'

def build():
    if os.name!='nt': raise RuntimeError('Run on Windows.')
    if not (GAME/'Cargo.toml').is_file(): raise RuntimeError('The native engine source (native) is missing. Extract the complete VOID ZIP.')
    if not os.environ.get('VOID_FORCE_ENGINE_BUILD') and ready():
        print('Native engine cache hit: verified executable and source unchanged.'); return
    if not shutil.which('cargo'): raise RuntimeError('Rust and MSVC build tools required.')
    check_paths()
    started=time.monotonic()
    env=os.environ.copy()
    for k in ('RUSTFLAGS','CARGO_ENCODED_RUSTFLAGS','VOID_NATIVE_DIR'): env.pop(k,None)
    base=Path(os.environ.get('LOCALAPPDATA',str(ROOT/'setup'/'engine-build')))/'VOID'/'build-cache'
    print('Compiling the native engine (1 of 2): the game library.',flush=True)
    made=cargo(GAME,base/'native-game',['void-native-game'],env,SHARED)
    for name in PARTS:
        if not (made/name).is_file(): raise RuntimeError(f'Build output missing: {name}')
    print('Compiling the native engine (2 of 2): the starter.',flush=True)
    out=cargo(NATIVE,base/'native',['void-native'],dict(env,VOID_NATIVE_DIR=str(made)))/'void-native.exe'
    if not out.is_file() or out.stat().st_size<1000000: raise RuntimeError('Build output missing: void-native.exe')
    tmp=BIN.with_suffix('.new'); shutil.copy2(out,tmp); os.replace(tmp,BIN)
    MARKER.write_text(json.dumps({'binary':sha(BIN),'revision':revision()},indent=1)+'\n',encoding='utf-8')
    print(f'Native engine installed in {time.monotonic()-started:.0f}s ({BIN.stat().st_size/(1024*1024):.0f} MiB).')

if __name__=='__main__':
    try:
        if sys.argv[1:]==['--check']: sys.exit(0 if ready() else 1)
        build()
    except (OSError,ValueError,KeyError,RuntimeError,subprocess.CalledProcessError) as e:
        print('VOID native engine build failed:',e,file=sys.stderr)
        sys.exit(1)
