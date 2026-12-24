import io
import re
import subprocess
import sys
import tokenize
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
HASH_SUFFIXES = {".sh", ".chroot", ".preset", ".network", ".link", ".mount", ".env", ".yml", ".yaml", ".toml", ".conf", ".nft", ".ps1", ".service", ".rb"}
SLASH_SUFFIXES = {".rs", ".js", ".mjs", ".ts", ".css", ".astro"}
RUST_LITERAL = re.compile(
    r'''b?r(#*)".*?"\1|b?"(?:\\.|[^"\\])*"|b?'(?:\\(?:x[0-9a-fA-F]{2}|u\{[^}]*\}|.)|[^'\\])\'''', re.S
)
SCRIPT_LITERAL = re.compile(
    r'''"(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*'|`(?:\\.|[^`\\])*`|url\([^)]*\)|https?://''', re.S
)
HASH_COMMENT = re.compile(r"^\s*#(?!!|requires\b|Requires\b|cloud-config$)")
SLASH_COMMENT = re.compile(r"//|/\*")


def tracked_files():
    listing = subprocess.run(
        ["git", "ls-files", "-co", "--exclude-standard", "-z"],
        cwd=ROOT,
        check=True,
        capture_output=True,
    ).stdout
    return [ROOT / name for name in listing.decode().split("\0") if name]


def blank(match):
    return re.sub(r"[^\n]", " ", match.group(0))


def python_comments(text):
    for token in tokenize.generate_tokens(io.StringIO(text).readline):
        if token.type == tokenize.COMMENT and not token.string.startswith("#!"):
            yield token.start[0]


def comments(path, text):
    if path.suffix == ".py":
        yield from python_comments(text)
    elif path.suffix in HASH_SUFFIXES:
        for number, line in enumerate(text.splitlines(), 1):
            if HASH_COMMENT.match(line):
                yield number
    elif path.suffix in SLASH_SUFFIXES:
        literal = RUST_LITERAL if path.suffix == ".rs" else SCRIPT_LITERAL
        for number, line in enumerate(literal.sub(blank, text).splitlines(), 1):
            if SLASH_COMMENT.search(line):
                yield number


def main():
    found = []
    for path in tracked_files():
        if not path.is_file():
            continue
        try:
            text = path.read_text(encoding="utf-8")
        except UnicodeDecodeError:
            continue
        found += [f"{path.relative_to(ROOT)}:{line}" for line in comments(path, text)]
    for location in found:
        print(f"comment found: {location}")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
