import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RELEASES = "https://github.com/PRAVEENCHOURASIA01/mayfly/releases"


def main():
    if len(sys.argv) not in (3, 4):
        raise SystemExit("usage: make_installers.py <public-key> <folder> [test-server]")
    words = Path(sys.argv[1]).read_text().split()
    if len(words) < 2 or words[0] != "ssh-ed25519":
        raise SystemExit(f"{sys.argv[1]} holds no Ed25519 public key")
    folder = Path(sys.argv[2])
    folder.mkdir(parents=True, exist_ok=True)
    values = {
        "@RELEASES@": sys.argv[3] if len(sys.argv) == 4 else RELEASES,
        "@KEY@": " ".join(words[:2]),
        "@PROTOCOLS@": "=http" if len(sys.argv) == 4 else "=https",
    }
    for name in ("install.sh", "install.ps1"):
        text = (ROOT / "install" / name).read_text()
        for mark, value in values.items():
            if text.count(mark) != 1:
                raise SystemExit(f"{name} must hold {mark} once")
            text = text.replace(mark, value)
        (folder / name).write_text(text)


if __name__ == "__main__":
    main()
