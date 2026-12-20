"""Check local build metadata and optionally extract notes for a manual build."""
import json
import os
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

def verify_checkout(root=ROOT):
    version = json.loads((root / "launcher/package.json").read_text(encoding="utf-8")).get("version")
    if (not isinstance(version, str)
            or not re.fullmatch(r"(?:0|[1-9][0-9]*)(?:\.(?:0|[1-9][0-9]*)){2}", version)
            or any(int(part) > 0xffffffff for part in version.split("."))):
        raise ValueError("launcher/package.json requires a valid major.minor.patch version")
    if json.loads((root / "launcher/src-tauri/tauri.conf.json").read_text(encoding="utf-8"))["version"] != version:
        raise ValueError("Local version mismatch in tauri.conf.json")
    cargo = (root / "launcher/src-tauri/Cargo.toml").read_text(encoding="utf-8")
    if re.search(r'(?m)^version\s*=\s*"([^"]+)"', cargo).group(1) != version:
        raise ValueError("Cargo package version mismatch")
    lock = (root / "launcher/src-tauri/Cargo.lock").read_text(encoding="utf-8")
    if f'name = "void-launcher"\nversion = "{version}"' not in lock:
        raise ValueError("Cargo lockfile version mismatch")
    return version

def main():
    version = verify_checkout()
    manifest = json.loads((ROOT / "update.json").read_text(encoding="utf-8"))
    if manifest != {"schema": 1, "channel": "stable", "version": version, "release_series": "public"}:
        raise ValueError("Public update manifest mismatch")
    if sys.argv[1:] == ["--check-only"]:
        print(f"Verified local launcher version {version}")
        return
    changelog = (ROOT / "changelog.md").read_text(encoding="utf-8")
    match = re.search(r"(?m)^## \[" + re.escape(version) + r"\][^\n]*\n", changelog)
    if not match:
        raise ValueError("Missing release changelog")
    tail = changelog[match.end():]
    next_heading = re.search(r"(?m)^## ", tail)
    notes = tail[:next_heading.start()] if next_heading else tail
    if not notes.strip():
        raise ValueError("Empty release changelog")
    (ROOT / "release-notes.md").write_text(notes.strip() + "\n", encoding="utf-8")
    if "GITHUB_OUTPUT" in os.environ:
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as out:
            out.write(f"version={version}\n")
    print(f"Verified public build {version}")

if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError) as exc:
        sys.exit(f"VOID local build check failed: {exc}")
