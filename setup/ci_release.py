"""Check release version fields and extract this version's changelog for CI."""
import json
import os
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

def main():
    version = json.loads((ROOT / "update.json").read_text(encoding="utf-8"))["version"]
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version):
        raise ValueError("Expected a numeric release version")
    for name in ("launcher/package.json", "launcher/src-tauri/tauri.conf.json"):
        if json.loads((ROOT / name).read_text(encoding="utf-8"))["version"] != version:
            raise ValueError("Version mismatch: " + name)
    cargo = (ROOT / "launcher/src-tauri/Cargo.toml").read_text(encoding="utf-8")
    if re.search(r'(?m)^version\s*=\s*"([^"]+)"', cargo).group(1) != version:
        raise ValueError("Cargo package version mismatch")
    lock = (ROOT / "launcher/src-tauri/Cargo.lock").read_text(encoding="utf-8")
    if f'name = "void-launcher"\nversion = "{version}"' not in lock:
        raise ValueError("Cargo lockfile version mismatch")
    changelog = (ROOT / "changelog.md").read_text(encoding="utf-8")
    match = re.search(r"(?m)^## \[" + re.escape(version) + r"\][^\n]*\n", changelog)
    if not match:
        raise ValueError("Missing release changelog")
    tail = changelog[match.end():]
    next_heading = re.search(r"(?m)^## \[", tail)
    notes = tail[:next_heading.start()] if next_heading else tail
    if not notes.strip():
        raise ValueError("Empty release changelog")
    (ROOT / "release-notes.md").write_text(notes.strip() + "\n", encoding="utf-8")
    if "GITHUB_OUTPUT" in os.environ:
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as out:
            out.write(f"version={version}\n")
    print(f"Verified release {version}")

if __name__ == "__main__":
    main()
