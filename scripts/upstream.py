import argparse
import json
import lzma
import re
import subprocess
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REPOSITORY = "https://github.com/PRAVEENCHOURASIA01/mayfly"
TOR_BROWSER = "https://aus1.torproject.org/torbrowser/update_3/release/download-linux-x86_64.json"
SUITES = [
    "https://deb.debian.org/debian/dists/trixie/main/binary-{arch}/Packages.xz",
    "https://deb.debian.org/debian/dists/trixie-updates/main/binary-{arch}/Packages.xz",
    "https://deb.debian.org/debian-security/dists/trixie-security/main/binary-{arch}/Packages.xz",
]
HTTP_ERROR = 22
ARCHES = {"arm64": "arm64", "x86-64": "amd64"}
VERSIONS = ROOT / "images" / "versions"
CARGO = ROOT / "Cargo.toml"


def fetch(address):
    command = ["curl", "--disable", "--fail", "--silent", "--show-error", "--location", "--proto", "=https", "--retry", "3", "--max-time", "120", "--user-agent", "mayfly", address]
    answer = subprocess.run(command, capture_output=True)
    if answer.returncode == HTTP_ERROR and b"404" in answer.stderr:
        return None
    if answer.returncode != 0:
        raise SystemExit(f"FAIL  {address}: {answer.stderr.decode().strip()}")
    return answer.stdout


def weight(character):
    if character == "~":
        return -1
    return ord(character) if character.isalpha() else ord(character) + 256


def compare_part(one, other):
    while one or other:
        words = [re.match(r"\D*", part).group() for part in (one, other)]
        letters = [[weight(character) for character in word] for word in words]
        longest = max(map(len, letters))
        letters = [line + [0] * (longest - len(line)) for line in letters]
        if letters[0] != letters[1]:
            return 1 if letters[0] > letters[1] else -1
        one, other = one[len(words[0]):], other[len(words[1]):]
        digits = [re.match(r"\d*", part).group() for part in (one, other)]
        numbers = [int(digit or 0) for digit in digits]
        if numbers[0] != numbers[1]:
            return 1 if numbers[0] > numbers[1] else -1
        one, other = one[len(digits[0]):], other[len(digits[1]):]
    return 0


def compare(one, other):
    parts = []
    for version in (one, other):
        epoch, colon, rest = version.partition(":")
        if not colon:
            epoch, rest = "0", version
        upstream, dash, revision = rest.rpartition("-")
        parts.append((int(epoch), upstream if dash else rest, revision if dash else "0"))
    (epoch, upstream, revision), (other_epoch, other_upstream, other_revision) = parts
    return (epoch > other_epoch) - (epoch < other_epoch) or compare_part(upstream, other_upstream) or compare_part(revision, other_revision)


def pinned_browser():
    return re.search(r"^TOR_BROWSER_VERSION=(.+)$", VERSIONS.read_text(), re.M).group(1)


def order(version):
    return [int(part) for part in version.split(".")]


def new_browser():
    current = pinned_browser()
    newest = json.loads(fetch(TOR_BROWSER))["version"]
    if not re.fullmatch(r"\d+(\.\d+){1,3}", newest):
        raise SystemExit(f"FAIL  the Tor Project's list names an unexpected version: {newest!r}")
    return newest if order(newest) > order(current) else None


def released_packages(arch, folder):
    name = f"{arch}-sbom.cdx.json"
    text = (folder / name).read_text() if folder else fetch(f"{REPOSITORY}/releases/latest/download/{name}")
    if text is None or text.lstrip()[:1] not in (b"{", "{"):
        return None
    return {part["name"]: part["version"] for part in json.loads(text)["components"] if part.get("purl", "").startswith("pkg:deb/")}


def suite(address):
    text = fetch(address)
    if text is None:
        raise SystemExit(f"FAIL  {address} does not exist")
    for paragraph in lzma.decompress(text).decode().split("\n\n"):
        name = re.search(r"^Package: ([a-z0-9][a-z0-9.+-]*)$", paragraph, re.M)
        version = re.search(r"^Version: ([A-Za-z0-9.+:~-]+)$", paragraph, re.M)
        if name and version:
            yield name.group(1), version.group(1)


def changed_packages(folder):
    changed = {}
    for arch, debian in ARCHES.items():
        released = released_packages(arch, folder)
        if released is None:
            return None
        for address in SUITES:
            for name, version in suite(address.format(arch=debian)):
                if name in released and compare(version, changed.get(name, released[name])) > 0:
                    changed[name] = version
    return changed


def next_version():
    major, minor, patch = tomllib.loads(CARGO.read_text())["workspace"]["package"]["version"].split(".")
    return f"{major}.{minor}.{int(patch) + 1}"


def apply(browser, packages):
    version = next_version()
    old = tomllib.loads(CARGO.read_text())["workspace"]["package"]["version"]
    if browser:
        VERSIONS.write_text(re.sub(r"^TOR_BROWSER_VERSION=.+$", f"TOR_BROWSER_VERSION={browser}", VERSIONS.read_text(), flags=re.M))
    CARGO.write_text(CARGO.read_text().replace(f'version = "{old}"', f'version = "{version}"', 1))
    for lock in (ROOT / "Cargo.lock", ROOT / "fuzz" / "Cargo.lock"):
        lock.write_text(re.sub(rf'(name = "mayfly-[a-z]+"\nversion = )"{re.escape(old)}"', rf'\1"{version}"', lock.read_text()))
    lines = [f"- Tor Browser {browser}."] if browser else []
    if packages:
        lines.append(f"- Debian updates: {', '.join(packages)}.")
    log = ROOT / "CHANGELOG.md"
    log.write_text(log.read_text().replace("# Changelog\n", f"# Changelog\n\n## {version}\n\n" + "\n".join(lines) + "\n", 1))
    return version


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--apply", action="store_true")
    parser.add_argument("--release", type=Path)
    options = parser.parse_args()
    browser = new_browser()
    packages = changed_packages(options.release)
    print(f"INFO  Tor Browser: {f'{browser} is new' if browser else f'{pinned_browser()} is the newest'}")
    if packages is None:
        print("INFO  Debian: there is no release to compare with")
        return
    print(f"INFO  Debian: {len(packages)} packages are newer than in the last release")
    for name, version in sorted(packages.items()):
        print(f"      {name} {version}")
    if options.apply and (browser or packages):
        print(f"VERSION {apply(browser, sorted(packages))}")


if __name__ == "__main__":
    main()
