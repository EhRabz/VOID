"""Developer build step: append the verified local engine to the Windows launcher.
End users need only the resulting VOID.exe, never this script or Python.
"""
import json, os, shutil, struct, sys
from pathlib import Path
from ci_release import verify_checkout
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
    print(f"Packed build {version}: engine SHA256 {sha(engine)}; launcher SHA256 {sha(target)}")
    print(f"Open this exact executable: {target.resolve()}")
    print(f"Packed VOID.exe: {target.stat().st_size / (1024*1024):.1f} MiB (launcher + verified patched engine + original engine).")
    if target.stat().st_size > 100 * 1024 * 1024:
        print("Older Python updaters have a 100 MiB limit; those users must download this release manually.")

def main():
    if sys.argv[1:] == ["--check-engine"]:
        version = verify_checkout()
        m = json.loads(MARKER.read_text(encoding="utf-8"))
        if m.get("version") != version or m.get("revision") != recipe_revision() or m.get("binary") != sha(BIN) or m.get("original") != ORIGINAL or sha(BACKUP) != ORIGINAL:
            raise ValueError("Engine missing or incompatible; a normal engine build is required.")
        return
    if len(sys.argv) != 2:
        raise ValueError("Usage: pack_release.py PATH_TO_COMPILED_LAUNCHER")
    version = verify_checkout()
    pack(Path(sys.argv[1]), BIN, MARKER, BACKUP, ROOT / "VOID.exe", version, recipe_revision(), ORIGINAL)

if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError) as e:
        print("VOID local packaging failed:", e, file=sys.stderr)
        sys.exit(1)
