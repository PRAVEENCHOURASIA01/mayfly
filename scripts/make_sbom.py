import json
import subprocess
import sys
import tomllib
import uuid
from pathlib import Path
from urllib.parse import quote

ROOT = Path(__file__).resolve().parent.parent


def pins():
    lines = (ROOT / "images" / "versions").read_text().splitlines()
    return dict(line.split("=", 1) for line in lines if line)


def crate(package):
    return {
        "type": "library",
        "bom-ref": f"pkg:cargo/{package['name']}@{package['version']}",
        "name": package["name"],
        "version": package["version"],
        "purl": f"pkg:cargo/{package['name']}@{package['version']}",
        "hashes": [{"alg": "SHA-256", "content": package["checksum"]}],
    }


def crates():
    shipped = subprocess.run(
        ["cargo", "tree", "--locked", "--workspace", "--target", "all", "-e", "normal", "--prefix", "none", "--format", "{p}"],
        cwd=ROOT, check=True, capture_output=True, text=True,
    ).stdout
    used = {tuple(line.split()[:2]) for line in shipped.splitlines() if line}
    locked = tomllib.loads((ROOT / "Cargo.lock").read_text())["package"]
    return [crate(package) for package in locked if "checksum" in package and (package["name"], f"v{package['version']}") in used]


def debian(image, package):
    purl = f"pkg:deb/debian/{quote(package['name'], safe='')}@{quote(package['version'], safe='')}?arch={package['architecture']}&distro=trixie"
    return {
        "type": "library",
        "bom-ref": f"{image}/{purl}",
        "group": image,
        "name": package["name"],
        "version": package["version"],
        "purl": purl,
    }


def upstream(image, name, version):
    return {
        "type": "application",
        "bom-ref": f"{image}/{name}@{version}",
        "group": image,
        "name": name,
        "version": version,
        "supplier": {"name": "The Tor Project", "url": ["https://www.torproject.org"]},
    }


def main():
    if len(sys.argv) != 5:
        raise SystemExit("usage: make_sbom.py <images> <arch> <version> <sbom.json>")
    images, arch, version, target = Path(sys.argv[1]), sys.argv[2], sys.argv[3], Path(sys.argv[4])
    tor_browser = pins()["TOR_BROWSER_VERSION"]
    parts = crates()
    for image in ("gateway", "desktop"):
        packages = json.loads((images / f"{image}.manifest").read_text())["packages"]
        parts += [debian(image, package) for package in packages]
    parts.append(upstream("gateway", "tor-expert-bundle", tor_browser))
    parts.append(upstream("desktop", "tor-browser", tor_browser))
    bill = {
        "$schema": "http://cyclonedx.org/schema/bom-1.6.schema.json",
        "bomFormat": "CycloneDX",
        "specVersion": "1.6",
        "version": 1,
        "metadata": {
            "component": {
                "type": "application",
                "bom-ref": f"mayfly@{version}+{arch}",
                "name": f"mayfly-{arch}",
                "version": version,
                "licenses": [{"license": {"id": "GPL-3.0-or-later"}}],
            }
        },
        "components": sorted(parts, key=lambda part: part["bom-ref"]),
    }
    name = uuid.uuid5(uuid.NAMESPACE_URL, json.dumps(bill, sort_keys=True))
    bill["serialNumber"] = f"urn:uuid:{name}"
    target.write_text(json.dumps(bill, indent=1) + "\n")


if __name__ == "__main__":
    main()
