"""VOID binary release updater; no source compilation."""
import ctypes, hashlib, json, os, re, shutil, subprocess, sys, time, urllib.error, urllib.request, urllib.parse, uuid
from contextlib import contextmanager
from pathlib import Path, PurePosixPath

REPO = 'EhRabz/VOID'
API = 'https://api.github.com/repos/' + REPO
RAW = 'https://raw.githubusercontent.com/' + REPO + '/'
ROOT = Path(__file__).resolve().parent.parent
SHA = re.compile(r'[0-9a-f]{40}\Z')
VERSION = re.compile(r'(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\Z')
MAX_FILE = 100 * 1024 * 1024
MAX_TOTAL = 1024 * 1024 * 1024
ROOT_FILES = {'Build VOID.cmd', 'README.md', 'LICENSE', 'changelog.md', 'update.json'}
LAUNCHER_FILES = {'index.html', 'package.json', 'pnpm-lock.yaml', 'pnpm-workspace.yaml', 'tsconfig.json', 'src-tauri/Cargo.toml', 'src-tauri/Cargo.lock', 'src-tauri/build.rs', 'src-tauri/tauri.conf.json'}
PREFIXES = ('src/', 'public/', 'src-tauri/src/', 'src-tauri/icons/', 'src-tauri/capabilities/', 'src-tauri/gen/schemas/')
EXTRA = ('VOID.exe', 'setup/engine.json', 'setup/original/larp.exe', 'setup/engine-build/source.zip')

def version(v):
    if not isinstance(v, str) or len(v) > 32 or not VERSION.fullmatch(v):
        raise ValueError('Invalid release version')
    return tuple(map(int, v.split('.')))

def get(url, limit):
    req = urllib.request.Request(url, headers={'User-Agent': 'VOID-Updater/1', 'Accept': 'application/json' if url.startswith(API) else '*/*'})
    # GitHub is busy at times: ask again, later each time.
    for wait in (1, 2, 4, 8, None):
        try:
            with urllib.request.urlopen(req, timeout=40) as response:
                data = response.read(limit + 1)
            break
        except urllib.error.HTTPError as e:
            if wait is None or e.code not in (408, 429) and e.code < 500:
                raise
        except (urllib.error.URLError, TimeoutError, ConnectionError):
            if wait is None:
                raise
        time.sleep(wait)
    if len(data) > limit:
        raise ValueError('GitHub response exceeds allowed size')
    return data

def api(path):
    return json.loads(get(API + path, 8 * 1024 * 1024))

def raw(commit, path, limit):
    if not SHA.fullmatch(commit):
        raise ValueError('Invalid commit ID')
    return get(RAW + commit + '/' + urllib.parse.quote(path, safe='/'), limit)

def manifest(commit):
    m = json.loads(raw(commit, 'update.json', 65536))
    if m.get('schema') != 1 or m.get('channel') != 'stable':
        raise ValueError('Unsupported update manifest')
    version(m.get('version'))
    return m

def release(current=None):
    r = api('/releases/latest')
    tag = r['tag_name']
    v = tag.removeprefix('v')
    version(v)
    if r.get('draft') or r.get('prerelease'):
        raise ValueError('Not a stable release')
    if current is not None and version(v) < version(current):
        return v, '0' * 40, {}
    assets = [a for a in r['assets'] if a['name'] == 'VOID.exe']
    if len(assets) != 1:
        raise ValueError('Release must contain VOID.exe')
    a = assets[0]
    digest = a.get('digest') or ''
    size = a['size']
    url = 'https://github.com/' + REPO + '/releases/download/' + urllib.parse.quote(tag, safe='') + '/VOID.exe'
    if not re.fullmatch(r'sha256:[0-9a-f]{64}', digest) or type(size) is not int or not 0 < size <= MAX_FILE or a.get('state') != 'uploaded' or a['browser_download_url'] != url:
        raise ValueError('Invalid launcher release asset')
    # Main may receive dependency fixes without a new launcher. Never mix
    # dependency files from a different advertised version.
    commit = api('/git/ref/heads/main')['object']['sha']
    if manifest(commit)['version'] != v:
        commit = api('/commits/' + urllib.parse.quote(tag, safe=''))['sha']
        if manifest(commit)['version'] != v:
            raise ValueError('No matching repository snapshot for release')
    tree_sha = api('/git/commits/' + commit)['tree']['sha']
    if not SHA.fullmatch(tree_sha):
        raise ValueError('Invalid tree ID')
    repo_files = plan(api('/git/trees/' + tree_sha + '?recursive=1'))
    files = {name: (info[0], info[1], RAW + commit + '/' + urllib.parse.quote(name, safe='/')) for name, info in repo_files.items()}
    files['VOID.exe'] = (size, digest[7:], url)
    if sum(f[0] for f in files.values()) > MAX_TOTAL:
        raise ValueError('Release exceeds size limit')
    token = hashlib.sha256(json.dumps([r['id'], v, commit, files], sort_keys=True).encode()).hexdigest()[:40]
    return v, token, files

def binary_matches(path, info):
    if not path.is_file() or path.stat().st_size != info[0]:
        return False
    h = hashlib.sha1() if len(info[1]) == 40 else hashlib.sha256()
    if len(info[1]) == 40:
        h.update(b'blob ' + str(info[0]).encode() + b'\0')
    with path.open('rb') as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b''):
            h.update(chunk)
    return h.hexdigest() == info[1]

def check(current):
    v, token, files = release(current)
    files = effective_files(ROOT, files)
    available = version(v) > version(current) or (version(v) == version(current) and any(not binary_matches(checked(ROOT, n), f) for n, f in files.items()))
    return {'version': v, 'commit': token, 'available': available}

def safe_path(name):
    if not isinstance(name, str) or len(name) > 240 or '\\' in name or ':' in name or name.startswith('/'):
        raise ValueError('Unsafe path')
    parts = name.split('/')
    for p in parts:
        if not p or p in ('.', '..') or p.endswith(('.', ' ')) or any(ord(c) < 32 or c in '<>"|?*' for c in p):
            raise ValueError('Unsafe path: ' + name)
        if re.fullmatch(r'(?i:CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9])', p.split('.')[0]):
            raise ValueError('Reserved path: ' + name)
    return PurePosixPath(name)

def managed(name):
    p = safe_path(name)
    if name in ROOT_FILES:
        return True
    if p.parts[0] == 'setup':
        return name in ('setup/engine.json', 'setup/original/larp.exe') or (len(p.parts) == 2 and p.suffix in ('.py', '.rs', '.ps1', '.json'))
    if p.parts[0] == 'launcher':
        suffix = name[len('launcher/'):]
        return False  # launcher source is embedded in the compiled executable
    return p.parts[0] == 'bin' and len(p.parts) >= 2 and p.suffix.lower() in ('.exe', '.dll', '.dxil', '.txt', '.ini', '.json', '.md', '.license', '.pdb', '.bin', '.views', '.interface')

def plan(tree):
    if tree.get('truncated'):
        raise ValueError('GitHub tree is incomplete')
    files = {}
    seen = set()
    total = 0
    for row in tree['tree']:
        name = row['path']
        if row['type'] == 'tree' or not managed(name):
            continue
        size = row.get('size')
        if row['type'] != 'blob' or row['mode'] not in ('100644', '100755') or not SHA.fullmatch(row.get('sha', '')) or type(size) is not int or not 0 <= size <= MAX_FILE:
            raise ValueError('Unsupported Git object: ' + name)
        if name.casefold() in seen:
            raise ValueError('Case-insensitive path collision')
        seen.add(name.casefold()); total += size
        files[name] = (size, row['sha'])
    if total > MAX_TOTAL or len(files) > 4000:
        raise ValueError('Release exceeds size limit')
    for required in ('update.json', 'setup/update.py', 'bin/larp.exe'):
        if required not in files:
            raise ValueError('Release missing ' + required)
    return files

def checked(root, name):
    p = root.joinpath(*safe_path(name).parts)
    for q in (p, *p.parents):
        if q == root:
            break
        try:
            info = q.lstat()
        except FileNotFoundError:
            continue
        if q.is_symlink() or getattr(info, 'st_file_attributes', 0) & 0x400:
            raise ValueError('Refusing symlink or reparse point: ' + str(q))
    if not p.resolve().is_relative_to(root.resolve()):
        raise ValueError('Path escapes installation')
    return p

def blob(data):
    return hashlib.sha1(b'blob ' + str(len(data)).encode() + b'\0' + data).hexdigest()

def matches(data, info):
    return len(data) == info[0] and blob(data) == info[1]

def stage_files(root, stage, commit, files):
    for name, info in files.items():
        local = checked(root, name)
        candidates = [local]
        if name == 'bin/larp.exe':
            candidates.append(checked(root, 'setup/original/larp.exe'))
        data = None
        for candidate in candidates:
            if candidate.is_file() and candidate.stat().st_size == info[0]:
                b = candidate.read_bytes()
                if matches(b, info):
                    data = b; break
        if data is None:
            print('Fetching', name, flush=True)
            data = raw(commit, name, info[0])
        if not matches(data, info):
            raise ValueError('Git blob mismatch: ' + name)
        target = checked(stage, name); target.parent.mkdir(parents=True, exist_ok=True); target.write_bytes(data)

def validate_stage(stage, target):
    for path in ('update.json', 'launcher/package.json', 'launcher/src-tauri/tauri.conf.json'):
        if json.loads((stage / path).read_text(encoding='utf-8')).get('version') != target:
            raise ValueError('Version mismatch: ' + path)
    cargo = (stage / 'launcher/src-tauri/Cargo.toml').read_text(encoding='utf-8')
    if not re.search(r'^version\s*=\s*"' + re.escape(target) + r'"\s*$', cargo, re.M):
        raise ValueError('Cargo version mismatch')

def wait_for_launcher(pid):
    if os.name != 'nt':
        raise RuntimeError('Installation requires Windows')
    from ctypes import wintypes
    k = ctypes.WinDLL('kernel32', use_last_error=True)
    k.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]; k.OpenProcess.restype = wintypes.HANDLE
    k.WaitForSingleObject.argtypes = [wintypes.HANDLE, wintypes.DWORD]; k.WaitForSingleObject.restype = wintypes.DWORD
    k.CloseHandle.argtypes = [wintypes.HANDLE]; k.CloseHandle.restype = wintypes.BOOL
    h = k.OpenProcess(0x00100000, False, pid)
    if not h:
        if ctypes.get_last_error() == 87: return
        raise OSError(ctypes.get_last_error(), 'Could not wait for launcher')
    try:
        if k.WaitForSingleObject(h, 30000) != 0: raise RuntimeError('Launcher did not exit')
    finally:
        k.CloseHandle(h)

def no_running_processes():
    import csv
    for exe in ('VOID.exe', 'larp.exe'):
        output = subprocess.check_output(['tasklist.exe', '/FO', 'CSV', '/NH', '/FI', 'IMAGENAME eq ' + exe], text=True, errors='replace')
        if any(r and r[0].casefold() == exe.casefold() for r in csv.reader(output.splitlines())):
            raise RuntimeError('Close all VOID and larp.exe instances before updating')

def effective_files(root, files):
    files = dict(files)
    # A source-only repository contains stock larp.exe; do not downgrade an
    # existing locally patched engine. A published patched engine and its
    # metadata must be synchronized together.
    if 'bin/larp.exe' in files and 'setup/engine.json' not in files:
        engine = checked(root, 'bin/larp.exe')
        if engine.is_file() and not binary_matches(engine, files['bin/larp.exe']):
            backup = checked(root, 'setup/original/larp.exe')
            marker = checked(root, 'setup/engine.json')
            if marker.is_file() and backup.is_file() and binary_matches(backup, files['bin/larp.exe']):
                files.pop('bin/larp.exe')
    return files

def stage_binary(root, stage, files):
    names = []
    for name, info in files.items():
        if binary_matches(checked(root, name), info):
            continue
        print('Downloading', name, flush=True)
        dst = checked(stage, name)
        dst.parent.mkdir(parents=True, exist_ok=True)
        req = urllib.request.Request(info[2], headers={'User-Agent': 'VOID-Updater/2'})
        with urllib.request.urlopen(req, timeout=60) as response, dst.open('wb') as out:
            remaining = info[0]
            while remaining:
                chunk = response.read(min(remaining, 1024 * 1024))
                if not chunk: raise ValueError('Truncated asset: ' + name)
                out.write(chunk); remaining -= len(chunk)
            if response.read(1): raise ValueError('Oversized asset: ' + name)
        if not binary_matches(dst, info):
            raise ValueError('File digest mismatch: ' + name)
        names.append(name)
    return sorted(names, key=lambda n: n == 'VOID.exe')

def install_files(root, stage, backup, names):
    # Back up the entire replacement set before changing any installed file.
    items = []
    for name in names:
        src, dst = checked(stage, name), checked(root, name)
        if not src.is_file(): raise ValueError('Missing staged file: ' + name)
        if dst.exists() and not dst.is_file(): raise ValueError('Destination is not a file: ' + name)
        if dst.is_file() and src.stat().st_size == dst.stat().st_size and src.read_bytes() == dst.read_bytes(): continue
        saved = checked(backup, name)
        existed = dst.is_file()
        if existed:
            saved.parent.mkdir(parents=True, exist_ok=True); shutil.copy2(dst, saved)
        items.append((name, existed))
    journal = backup / 'journal.json'
    journal.write_text(json.dumps(items, indent=2), encoding='utf-8')
    changed = []
    try:
        for name, existed in items:
            src, dst = checked(stage, name), checked(root, name)
            dst.parent.mkdir(parents=True, exist_ok=True)
            os.replace(src, dst); changed.append((name, existed))
    except BaseException:
        for name, existed in reversed(changed):
            dst = checked(root, name)
            if existed: shutil.copy2(checked(backup, name), dst)
            else: dst.unlink(missing_ok=True)
        (backup / 'settled').write_text('rolled back', encoding='utf-8')
        raise
    (backup / 'settled').write_text('installed', encoding='utf-8')

@contextmanager
def active_lock(root):
    if os.name != 'nt': raise RuntimeError('Installation requires Windows')
    import msvcrt
    path = checked(root, '.void-update/active.lock')
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open('a+b') as lock:
        lock.seek(0, 2)
        if lock.tell() == 0: lock.write(b'0'); lock.flush()
        lock.seek(0)
        try: msvcrt.locking(lock.fileno(), msvcrt.LK_NBLCK, 1)
        except OSError: raise RuntimeError('An updater or recovery process is already running')
        try: yield
        finally:
            lock.seek(0); msvcrt.locking(lock.fileno(), msvcrt.LK_UNLCK, 1)

def recover(root):
    # Explicit recovery after interruption; never run concurrently with an installer.
    with active_lock(root):
        no_running_processes()
        pending = checked(root, '.void-update/pending')
        if not pending.exists(): raise RuntimeError('No interrupted update is pending')
        area = pending.parent
        journals = sorted((p for p in area.glob('*/backup/journal.json') if not (p.parent / 'settled').exists()), key=lambda p: p.stat().st_mtime)
        if len(journals) > 1: raise RuntimeError('Multiple unsettled journals; restore from backups manually')
        if journals:
            journal = journals[0]; backup = journal.parent.resolve()
            if not backup.is_relative_to(area.resolve()): raise ValueError('Unsafe backup')
            items = json.loads(journal.read_text(encoding='utf-8'))
            for name, existed in items:
                if not (managed(name) or name in EXTRA) or type(existed) is not bool: raise ValueError('Invalid recovery journal')
                if existed and not checked(backup, name).is_file(): raise ValueError('Missing backup: ' + name)
            for name, existed in reversed(items):
                dst = checked(root, name)
                if existed:
                    dst.parent.mkdir(parents=True, exist_ok=True); shutil.copy2(checked(backup, name), dst)
                else: dst.unlink(missing_ok=True)
            (backup / 'settled').write_text('recovered', encoding='utf-8')
        pending.unlink(missing_ok=True)
        print('Interrupted update recovered. Open VOID.exe.')

def apply(current, target, commit, pid):
    with active_lock(ROOT.resolve()):
        apply_locked(current, target, commit, pid)

def apply_locked(current, target, commit, pid):
    root = ROOT.resolve(); pending = checked(root, '.void-update/pending'); area = pending.parent
    if not pending.is_file(): raise RuntimeError('Start updates from the launcher')
    work = area / (target + '-' + uuid.uuid4().hex[:10]); stage = work / 'stage'; backup = work / 'backup'
    success = False
    try:
        if version(target) < version(current) or not SHA.fullmatch(commit): raise ValueError('Update is older or invalid')
        wait_for_launcher(pid); no_running_processes()
        v, token, files = release(current)
        if v != target or token != commit:
            raise ValueError('Release changed; check again')
        stage.mkdir(parents=True); backup.mkdir()
        names = stage_binary(root, stage, effective_files(root, files))
        if 'bin/larp.exe' in files and 'setup/engine.json' in files:
            engine = checked(stage if 'bin/larp.exe' in names else root, 'bin/larp.exe')
            marker = checked(stage if 'setup/engine.json' in names else root, 'setup/engine.json')
            expected = json.loads(marker.read_text(encoding='utf-8'))['binary']
            if not binary_matches(engine, (engine.stat().st_size, expected)):
                raise ValueError('Published engine metadata does not match binary')
        no_running_processes()
        install_files(root, stage, backup, names)
        success = True
        print('Updated to VOID ' + target + '. Backup: ' + str(backup), flush=True)
    finally:
        if not (backup / 'journal.json').exists() or (backup / 'settled').exists():
            pending.unlink(missing_ok=True)
        else:
            print('Update interrupted during installation. Backup journal retained; do not remove pending until restored.', flush=True)
        if success: shutil.rmtree(stage, ignore_errors=True)
    if success: subprocess.Popen([str(root/'VOID.exe')], cwd=root)

def main():
    if len(sys.argv) == 2 and sys.argv[1] == 'recover':
        recover(ROOT.resolve()); return
    if len(sys.argv) == 3 and sys.argv[1] == 'check':
        print(json.dumps(check(sys.argv[2]))); return
    if len(sys.argv) == 6 and sys.argv[1] == 'apply':
        apply(sys.argv[2], sys.argv[3], sys.argv[4], int(sys.argv[5])); return
    raise ValueError('Usage: update.py check CURRENT, apply CURRENT TARGET COMMIT PID, or recover')

if __name__ == '__main__':
    try: main()
    except (Exception, KeyboardInterrupt) as e:
        print('VOID update failed: ' + str(e), file=sys.stderr, flush=True)
        if len(sys.argv) > 1 and sys.argv[1] == 'apply':
            try: input('Press Enter to close. Reopen VOID.exe if needed.')
            except (EOFError, KeyboardInterrupt): pass
        sys.exit(1)
