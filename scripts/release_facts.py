import json
import re
import subprocess
import sys
import time
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REPOSITORY = "https://github.com/PRAVEENCHOURASIA01/mayfly"
SITE = "https://praveenchourasia01.github.io/mayfly"


def version():
    return tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]["version"]


def changes(number):
    found = re.search(rf"^## {re.escape(number)}\n(.*?)(?=^## |\Z)", (ROOT / "CHANGELOG.md").read_text(), re.M | re.S)
    if not found or not found.group(1).strip():
        raise SystemExit(f"CHANGELOG.md says nothing about {number}")
    return found.group(1).strip()


def published(number):
    answer = subprocess.run(["gh", "release", "list", "--limit", "200", "--json", "tagName"], cwd=ROOT, check=True, capture_output=True, text=True).stdout
    return f"v{number}" in [release["tagName"] for release in json.loads(answer)]


def notes(number):
    return f"""{changes(number)}

**Every platform is experimental, and Mayfly is not independently audited.** Read [what it cannot do]({SITE}/limits/) first.

[How to install and verify]({SITE}/install/)

`SHA256SUMS` lists every file, and both manifests and this list are signed with the key in `keys/release.pub`. Check where a file was built with:

```bash
gh attestation verify <file> --repo PRAVEENCHOURASIA01/mayfly
```

The complete corresponding source of Mayfly is this repository at the tag `v{number}`. The images also contain unmodified packages from Debian 13 and the Tor Project; the `sbom` files name each one with its version, and Debian keeps the source of every version at [snapshot.debian.org](https://snapshot.debian.org).

Tor is a trademark of The Tor Project; all rights reserved. This product is not endorsed or sponsored by, or affiliated with, the Tor Project.
"""


def main():
    number = version()
    if sys.argv[1:] == ["--notes"]:
        print(notes(number), end="")
        return
    key = (ROOT / "keys" / "release.pub").read_text().split()
    if key[:1] != ["ssh-ed25519"]:
        raise SystemExit("keys/release.pub is empty. Run scripts/create_signing_key.sh first")
    changes(number)
    if published(number):
        raise SystemExit(f"v{number} is published already. Raise the version in Cargo.toml")
    print(f"version={number}")
    print(f"serial={time.strftime('%Y%m%d%H', time.gmtime())}")


if __name__ == "__main__":
    main()
