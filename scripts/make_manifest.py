import hashlib
import json
import sys
from pathlib import Path


def entry(folder, name):
    path = folder / name
    with path.open("rb") as file:
        digest = hashlib.file_digest(file, "sha256").hexdigest()
    return {"name": name, "size": path.stat().st_size, "sha256": digest}


def machine(folder, name):
    return {
        "kernel": entry(folder, f"{name}.vmlinuz"),
        "initrd": entry(folder, f"{name}.initrd"),
        "image": entry(folder, f"{name}.raw"),
        "command_line": (folder / f"{name}.cmdline").read_text().strip(),
    }


def programs(folder):
    prefix = "mayfly-"
    return {
        path.name.removeprefix(prefix).removesuffix(".exe"): entry(folder, path.name)
        for path in sorted(folder.glob(f"{prefix}*"))
    }


def pinned(root, name):
    for line in (root / "images" / "versions").read_text().splitlines():
        key, _, value = line.partition("=")
        if key == name:
            return value
    raise SystemExit(f"{name} is not pinned in images/versions")


def main():
    if len(sys.argv) != 5:
        raise SystemExit("usage: make_manifest.py <images> <arch> <serial> <version>")
    folder = Path(sys.argv[1])
    root = Path(__file__).resolve().parent.parent
    manifest = {
        "format": 1,
        "serial": int(sys.argv[3]),
        "version": sys.argv[4],
        "architecture": sys.argv[2],
        "tor_browser": pinned(root, "TOR_BROWSER_VERSION"),
        "machines": {name: machine(folder, name) for name in ("gateway", "desktop")},
        "programs": programs(folder),
    }
    (folder / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")


if __name__ == "__main__":
    main()
