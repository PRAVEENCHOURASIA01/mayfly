import os
import sys
import tarfile
from pathlib import Path

FIXED_TIME = 1_700_000_000


def mode_of(path, link):
    if link:
        return 0o777
    if path.is_dir():
        return 0o755
    return 0o755 if os.access(path, os.X_OK) else 0o644


def entries(trees):
    found = {}
    for tree in trees:
        for path in sorted(tree.rglob("*")):
            name = path.relative_to(tree).as_posix()
            if path.name == ".DS_Store":
                continue
            earlier = found.get(name)
            if earlier and not (earlier.is_dir() and path.is_dir()):
                raise SystemExit(f"{name} is defined twice")
            found[name] = path
    return sorted(found.items())


def main():
    output, *trees = map(Path, sys.argv[1:])
    with tarfile.open(output, "w", format=tarfile.PAX_FORMAT) as archive:
        for name, path in entries(trees):
            entry = tarfile.TarInfo(name)
            entry.mtime = FIXED_TIME
            entry.uname = entry.gname = "root"
            entry.mode = mode_of(path, path.is_symlink())
            if path.is_symlink():
                entry.type = tarfile.SYMTYPE
                entry.linkname = os.readlink(path)
                archive.addfile(entry)
            elif path.is_dir():
                entry.type = tarfile.DIRTYPE
                archive.addfile(entry)
            else:
                entry.size = path.stat().st_size
                with path.open("rb") as content:
                    archive.addfile(entry, content)


if __name__ == "__main__":
    main()
