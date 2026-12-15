"""Developer build step: append the verified release engine to the Windows launcher.
End users need only the resulting VOID.exe, never this script or Python.
"""
import json, os, shutil, struct, sys
from pathlib import Path
from void_engine import ROOT, BIN, BACKUP, MARKER, ORIGINAL, sha, recipe_revision

MAGIC = b"VOIDPK01"
MAX_ENGINE = 128 * 1024 * 1024
MAX_EXE = 512 * 1024 * 1024

def pack(launcher, engine, marker, original, target, version, revision, stock_hash):
    m = json.loads(marker.read_text(encoding="utf-8"))
    if (m.get("version") != version or m.get("revision") != revision
            or m.get("binary") != sha(engine) or m.get("original") != stock_hash
            or sha(original) != stock_hash):
        raise ValueError("Engine recipe or version mismatch. Run the normal Build VOID.cmd first.")
    for p in (launcher, engine, original):
        with p.open("rb") as f:
            if f.read(2) != b"MZ":
                raise ValueError("Invalid Windows executable: " + str(p))
    sizes = (engine.stat().st_size, marker.stat().st_size, original.stat().st_size)
    if not (0 < sizes[0] <= MAX_ENGINE and 0 < sizes[1] <= 65536 and 0 < sizes[2] <= MAX_ENGINE):
        raise ValueError("Invalid payload sizes")
    if launcher.stat().st_size + sum(sizes) + 32 > MAX_EXE:
        raise ValueError("Packed executable exceeds updater size limit")
    tmp = target.with_name(target.name + ".packing")
    try:
        with tmp.open("wb") as out:
            for path in (launcher, engine, marker, original):
                with path.open("rb") as src:
                    shutil.copyfileobj(src, out)
            out.write(struct.pack("<QQQ8s", *sizes, MAGIC))
            out.flush()
            os.fsync(out.fileno())
        os.replace(tmp, target)
    finally:
        tmp.unlink(missing_ok=True)
    print(f"Packed VOID.exe: {target.stat().st_size / (1024*1024):.1f} MiB (launcher + verified patched engine + original engine).")
    if target.stat().st_size > 100 * 1024 * 1024:
        print("Older Python updaters have a 100 MiB limit; those users must download this release manually.")

def main():
    if len(sys.argv) != 2:
        raise ValueError("Usage: pack_release.py PATH_TO_COMPILED_LAUNCHER")
    version = json.loads((ROOT / "update.json").read_text(encoding="utf-8"))["version"]
    for relative in ("launcher/package.json", "launcher/src-tauri/tauri.conf.json"):
        if json.loads((ROOT / relative).read_text(encoding="utf-8"))["version"] != version:
            raise ValueError("Release version mismatch: " + relative)
    import re
    cargo = (ROOT / "launcher/src-tauri/Cargo.toml").read_text(encoding="utf-8")
    if not re.search(r'^version\s*=\s*"' + re.escape(version) + r'"\s*
    pack(Path(sys.argv[1]), BIN, MARKER, BACKUP, ROOT / "VOID.exe", version, recipe_revision(), ORIGINAL)

if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError) as e:
        print("VOID release packaging failed:", e, file=sys.stderr)
        sys.exit(1)
, cargo, re.M):
        raise ValueError("Release version mismatch: Cargo.toml")
    pack(Path(sys.argv[1]), BIN, MARKER, BACKUP, ROOT / "VOID.exe", version, recipe_revision(), ORIGINAL)

if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError) as e:
        print("VOID release packaging failed:", e, file=sys.stderr)
        sys.exit(1)
