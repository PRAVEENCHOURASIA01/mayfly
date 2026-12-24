import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
KEY = ROOT / "keys" / "release.pub"
DIST = ROOT / "site" / "dist"


def main():
    version = json.loads((ROOT / "site" / "src" / "data" / "release.json").read_text())["version"]
    if version is None:
        print("SKIP  there is no release, so the site offers no installer")
        return
    subprocess.run([sys.executable, "-I", ROOT / "scripts" / "make_installers.py", KEY, DIST], check=True)
    print(f"PASS  the site offers the installers of {version}")


if __name__ == "__main__":
    main()
