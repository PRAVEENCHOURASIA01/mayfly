import hashlib
import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PROGRAMS = {
    "arm64": ["aarch64-apple-darwin", "aarch64-unknown-linux-musl"],
    "x86-64": ["x86_64-unknown-linux-musl", "x86_64-pc-windows-msvc"],
}
PARTS = [f"{machine}.{part}" for machine in ("gateway", "desktop") for part in ("raw", "vmlinuz", "initrd")]
LARGEST_ASSET = 2 * 1024**3
LARGEST_SBOM = 16 * 1024**2
SBOM_FIELDS = ("bomFormat", "specVersion", "serialNumber")


def run(script, *words):
    subprocess.run([sys.executable, "-I", ROOT / "scripts" / script, *map(str, words)], check=True)


def program(found, target):
    name = "mayfly.exe" if "windows" in target else "mayfly"
    matches = [path for path in (found / f"host-{target}").rglob(name) if path.is_file()]
    if len(matches) != 1:
        raise SystemExit(f"FAIL  {len(matches)} programs for {target}")
    return matches[0]


def check_sbom(path):
    missing = [field for field in SBOM_FIELDS if not json.loads(path.read_text()).get(field)]
    if missing or path.stat().st_size > LARGEST_SBOM:
        raise SystemExit(f"FAIL  GitHub would not attest {path.name}: {', '.join(missing) or 'it is too large'}")


def gather(found, release, arch, version, serial):
    images = found / f"images-{arch}"
    with tempfile.TemporaryDirectory(dir=release.parent) as scratch:
        folder = Path(scratch)
        for name in (*PARTS, "gateway.cmdline", "desktop.cmdline"):
            shutil.copyfile(images / name, folder / name)
        for target in PROGRAMS[arch]:
            source = program(found, target)
            shutil.copyfile(source, folder / f"mayfly-{target}{source.suffix}")
        run("make_manifest.py", folder, arch, serial, version)
        for name in ("gateway.cmdline", "desktop.cmdline"):
            (folder / name).unlink()
        for path in sorted(folder.iterdir()):
            shutil.move(path, release / f"{arch}-{path.name}")
    sbom = release / f"{arch}-sbom.cdx.json"
    run("make_sbom.py", images, arch, version, sbom)
    check_sbom(sbom)


def main():
    if len(sys.argv) != 5:
        raise SystemExit("usage: gather_release.py <artifacts> <release> <version> <serial>")
    found, release = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
    if release.exists():
        raise SystemExit(f"{release} exists already")
    release.mkdir(parents=True)
    for arch in PROGRAMS:
        gather(found, release, arch, sys.argv[3], sys.argv[4])
    lines = []
    for path in sorted(release.iterdir()):
        if path.stat().st_size >= LARGEST_ASSET:
            raise SystemExit(f"FAIL  {path.name} is larger than GitHub allows for one file")
        with path.open("rb") as file:
            lines.append(f"{hashlib.file_digest(file, 'sha256').hexdigest()}  {path.name}\n")
    (release / "SHA256SUMS").write_text("".join(lines))
    print(f"PASS  {len(lines)} files, {sum(path.stat().st_size for path in release.iterdir()) / 1e6:.0f} MB")


if __name__ == "__main__":
    main()
