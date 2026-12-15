"""Reuse a verified, previously compiled VOID engine in a fresh full package."""
import hashlib, json, shutil, sys, zipfile
from pathlib import Path
from void_engine import ROOT,BIN,BACKUP,MARKER,WORK,COMMIT,ORIGINAL,sha,blob,HASHES,recipe_revision,archive_prefix

def reuse(old):
    old=old.resolve()
    if old==ROOT.resolve(): raise ValueError('Choose the prior installation, not this folder.')
    marker=old/'setup'/'engine.json'; backup=old/'setup'/'original'/'larp.exe'; engine=old/'bin'/'larp.exe'; archive=old/'setup'/'engine-build'/'source.zip'
    m=json.loads(marker.read_text(encoding='utf-8'))
    revision=recipe_revision()
    if m.get('revision')!=revision or m.get('binary')!=sha(engine) or sha(backup)!=ORIGINAL: raise ValueError('Prior engine does not match this release recipe; use normal build.')
    if sha(BIN) not in (ORIGINAL,m['binary']): raise ValueError('Destination engine is not an expected binary; use a fresh full extraction.')
    if BACKUP.exists() and sha(BACKUP)!=ORIGINAL: raise ValueError('Destination backup differs; refusing to overwrite.')
    with zipfile.ZipFile(archive) as z:
        prefix=archive_prefix(z)
        for path,h in HASHES.items():
            if blob(z.read(prefix+'/'+path).replace(b'\r\n',b'\n'))!=h: raise ValueError('Prior source archive differs: '+path)
    WORK.mkdir(parents=True,exist_ok=True);BACKUP.parent.mkdir(parents=True,exist_ok=True)
    for src,dst in [(archive,WORK/'source.zip'),(backup,BACKUP),(engine,BIN),(marker,MARKER)]:
        tmp=dst.with_name(dst.name+'.reuse-tmp');shutil.copy2(src,tmp);tmp.replace(dst)
    print('Verified prior engine reused. Run Build VOID.cmd normally; it will skip engine compilation. Then Build VOID.cmd forge.')

if __name__=='__main__':
    try:
        if len(sys.argv)!=2: raise ValueError('Usage: Build VOID.cmd reuse "path to prior VOID installation"')
        reuse(Path(sys.argv[1]))
    except (OSError,ValueError,KeyError,zipfile.BadZipFile) as e: print('Reuse:',e,file=sys.stderr);sys.exit(1)
