"""Reuse a verified, previously compiled VOID engine in a fresh full package."""
import hashlib, json, shutil, sys, zipfile
from pathlib import Path
from f10 import ROOT,BIN,BACKUP,MARKER,WORK,COMMIT,ORIGINAL,sha,blob,HASHES

def reuse(old):
    old=old.resolve()
    if old==ROOT.resolve(): raise ValueError('Choose the prior installation, not this folder.')
    marker=old/'setup'/'f10.json'; backup=old/'setup'/'original'/'larp.exe'; engine=old/'bin'/'larp.exe'; archive=old/'setup'/'f10-build'/'source.zip'
    m=json.loads(marker.read_text(encoding='utf-8'))
    revision=hashlib.sha256((ROOT/'setup'/'f10.py').read_bytes()+b''.join((ROOT/'setup'/n).read_bytes() for n in ('f10_batch.rs','f10_actions.rs','f10_view.rs','f10_mouse.rs','f10_mouse_window.rs','recall_audit.rs','recall_residency.rs','schedule.rs'))).hexdigest()
    if m.get('revision')!=revision or m.get('binary')!=sha(engine) or sha(backup)!=ORIGINAL: raise ValueError('Prior engine does not match this release recipe; use normal build.')
    if sha(BIN) not in (ORIGINAL,m['binary']): raise ValueError('Destination engine is not an expected binary; use a fresh full extraction.')
    if BACKUP.exists() and sha(BACKUP)!=ORIGINAL: raise ValueError('Destination backup differs; refusing to overwrite.')
    with zipfile.ZipFile(archive) as z:
        for path,h in HASHES.items():
            if blob(z.read('LarpCeption-'+COMMIT+'/'+path).replace(b'\r\n',b'\n'))!=h: raise ValueError('Prior source archive differs: '+path)
    WORK.mkdir(parents=True,exist_ok=True);BACKUP.parent.mkdir(parents=True,exist_ok=True)
    for src,dst in [(archive,WORK/'source.zip'),(backup,BACKUP),(engine,BIN),(marker,MARKER)]:
        tmp=dst.with_name(dst.name+'.reuse-tmp');shutil.copy2(src,tmp);tmp.replace(dst)
    print('Verified prior engine reused. Run Build VOID.cmd normally; it will skip engine compilation. Then Build VOID.cmd forge.')

if __name__=='__main__':
    try:
        if len(sys.argv)!=2: raise ValueError('Usage: Build VOID.cmd reuse "path to prior VOID installation"')
        reuse(Path(sys.argv[1]))
    except (OSError,ValueError,KeyError,zipfile.BadZipFile) as e: print('Reuse:',e,file=sys.stderr);sys.exit(1)
