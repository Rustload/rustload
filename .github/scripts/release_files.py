"""Gives the release files names people recognise, and writes the update manifest of the desktop app.

Usage: release_files.py <dist dir> <version> <owner/repo>

The names carry no version, so `releases/latest/download/<name>` always works. The app reads
`latest.json` from there and only installs a file whose signature (`<file>.sig`, made with the
project's updater key) checks out: the manifest holds the signatures, so the `.sig` files themselves
are not published.
"""

import json
import sys
from datetime import datetime, timezone
from pathlib import Path

dist, version, repository = Path(sys.argv[1]), sys.argv[2], sys.argv[3]
base = f"https://github.com/{repository}/releases/download/v{version}"

NAMES = {
    # The desktop app.
    f"Rustload_{version}_x64-setup.exe": "Rustload-Windows.exe",
    f"Rustload_{version}_x64-portable.zip": "Rustload-Windows-portable.zip",
    f"Rustload_{version}_universal.dmg": "Rustload-macOS.dmg",
    f"Rustload_{version}_universal.app.tar.gz": "Rustload-macOS-update.app.tar.gz",
    f"Rustload_{version}_amd64.AppImage": "Rustload-Linux.AppImage",
    f"Rustload_{version}_amd64.deb": "Rustload-Linux.deb",
    # The server without Docker.
    f"rustload-{version}-x86_64-unknown-linux-musl.tar.gz": "rustload-server-Linux-x86_64.tar.gz",
    f"rustload-{version}-aarch64-unknown-linux-musl.tar.gz": "rustload-server-Linux-ARM64.tar.gz",
    f"rustload-{version}-x86_64-pc-windows-msvc.zip": "rustload-server-Windows-x86_64.zip",
    f"rustload-{version}-aarch64-apple-darwin.tar.gz": "rustload-server-macOS-Apple-silicon.tar.gz",
    f"rustload-{version}-x86_64-apple-darwin.tar.gz": "rustload-server-macOS-Intel.tar.gz",
}

signatures = {}
for built, name in NAMES.items():
    if not (dist / built).is_file():
        sys.exit(f"missing {built}")
    (dist / built).rename(dist / name)
    signature = dist / f"{built}.sig"
    if signature.is_file():
        signatures[name] = signature.read_text(encoding="utf-8").strip()
        signature.unlink()


def entry(name: str) -> dict:
    if name not in signatures:
        sys.exit(f"missing the signature of {name}")
    return {"url": f"{base}/{name}", "signature": signatures[name]}


mac = entry("Rustload-macOS-update.app.tar.gz")
manifest = {
    "version": version,
    "notes": f"https://github.com/{repository}/releases/tag/v{version}",
    "pub_date": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "platforms": {
        "windows-x86_64": entry("Rustload-Windows.exe"),
        "darwin-aarch64": mac,
        "darwin-x86_64": mac,
        # Not the plain `linux-x86_64`: the .deb package would take it, and it cannot install an AppImage.
        "linux-x86_64-appimage": entry("Rustload-Linux.AppImage"),
    },
}
(dist / "latest.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
print(json.dumps(manifest, indent=2))
