"""Keep shared Cargo dependency caches but invalidate relocated/replaced workspace crates.

Archives may preserve source mtimes, and previously compiled build scripts can
contain absolute paths. Never use a shared local-package cache across unrelated
source identities without invalidating its local packages first.
"""
import hashlib
import os
from pathlib import Path
import re
import subprocess
import sys


def workspace_packages(source):
    manifests = sorted(source.glob('crates/*/Cargo.toml')) + sorted(source.glob('apps/*/Cargo.toml'))
    if not manifests:
        raise RuntimeError(f'No engine workspace packages found: {source}')
    names = []
    for manifest in manifests:
        package = re.search(r'(?ms)^\[package\]\s*\n(.*?)(?=^\[|\Z)', manifest.read_text(encoding='utf-8'))
        name = re.search(r'(?m)^name\s*=\s*"([a-zA-Z0-9_-]+)"', package.group(1)) if package else None
        if not name:
            raise RuntimeError(f'Cannot identify workspace package: {manifest}')
        names.append(name.group(1))
    if len(set(names)) != len(names):
        raise RuntimeError('Duplicate workspace package names')
    return names


def configure_deflate(source, env):
    root = (source / 'third-party' / 'libdeflate-1.27').resolve()
    required = ('libdeflate.h', 'lib/utils.c', 'lib/x86/cpu_features.c',
                'lib/arm/cpu_features.c', 'lib/deflate_decompress.c',
                'lib/zlib_decompress.c', 'lib/adler32.c')
    missing = [name for name in required if not (root / name).is_file()]
    if missing:
        raise RuntimeError(f'Incomplete bundled libdeflate at {root}: {", ".join(missing)}. Extract the complete VOID ZIP.')
    # Intentionally use this package's pinned sources, not a stale inherited override.
    env['LARP_DEFLATE_SRC'] = str(root)


def mark_cargo_cache(cache):
    # Cargo marks only the target folders it creates itself, and refuses to clean one without the mark.
    # This script creates the folder first. A folder with other contents is left alone.
    cache.mkdir(parents=True, exist_ok=True)
    tag = cache / 'CACHEDIR.TAG'
    if tag.exists():
        return
    ours = (cache / '.rustc_info.json').is_file() or any(cache.glob('.void-*-source-v2.sha256'))
    if ours or not any(cache.iterdir()):
        tag.write_text('Signature: 8a477f597d28d172789f06886806bc55\n'
                       '# This file is a cache directory tag created by the VOID build.\n', encoding='ascii')


def refresh_workspace_cache(source, env, profile, packages, revision, scope):
    cache = Path(env['CARGO_TARGET_DIR']).resolve()
    mark_cargo_cache(cache)
    cargo_profile = 'release' if profile == 'fast' else profile
    stamp = cache / f'.void-{scope}-{cargo_profile}-source-v2.sha256'
    digest = hashlib.sha256()
    digest.update(os.path.normcase(str(source.resolve())).encode('utf-8'))
    digest.update(b'\0')
    digest.update(revision.encode('utf-8'))
    digest.update(b'\0')
    digest.update('\0'.join(packages).encode('utf-8'))
    identity = digest.hexdigest()
    if stamp.is_file() and stamp.read_text(encoding='utf-8').strip() == identity:
        return
    # Only workspace packages are invalidated; downloaded dependencies, shader
    # caches, game caches and other profiles are not deleted.
    if (cache / cargo_profile).exists():
        print(f'Refresh {scope} {cargo_profile} local package cache for current source tree; retaining dependencies and shader cache.', flush=True)
        command = ['cargo', 'clean', '--target-dir', str(cache), '--profile', cargo_profile]
        for package in packages:
            command.extend(['-p', package])
        subprocess.run(command, cwd=source, env=env, check=True)
    # Commit only after successful invalidation. Atomic replace prevents torn stamps.
    tmp = stamp.with_name(f'{stamp.name}.{os.getpid()}.tmp')
    try:
        tmp.write_text(identity + '\n', encoding='utf-8')
        os.replace(tmp, stamp)
    finally:
        tmp.unlink(missing_ok=True)


def launcher_revision(source):
    digest = hashlib.sha256()
    for base in (source / 'src', source / 'icons', source / 'capabilities', source.parent / 'dist'):
        for p in sorted(base.rglob('*')):
            if p.is_file():
                digest.update(p.relative_to(source.parent).as_posix().encode('utf-8') + b'\0')
                digest.update(hashlib.sha256(p.read_bytes()).digest())
    for name in ('Cargo.toml', 'Cargo.lock', 'build.rs', 'tauri.conf.json'):
        digest.update(hashlib.sha256((source / name).read_bytes()).digest())
    return digest.hexdigest()


if __name__ == '__main__':
    try:
        if sys.argv[1:] != ['--launcher']:
            raise RuntimeError('Expected --launcher')
        source = Path(__file__).resolve().parent.parent / 'launcher' / 'src-tauri'
        refresh_workspace_cache(source, os.environ.copy(), 'release', ['void-launcher'],
                                launcher_revision(source), 'launcher')
    except (OSError, RuntimeError, subprocess.CalledProcessError) as exc:
        sys.exit(f'VOID cache preparation failed: {exc}')
