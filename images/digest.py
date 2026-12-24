import hashlib
import sys
import tarfile


def main():
    lines = []
    with tarfile.open(sys.argv[1], "r|xz") as archive:
        for entry in archive:
            if entry.isfile():
                digest = hashlib.sha256(archive.extractfile(entry).read()).hexdigest()
                lines.append((entry.name.removeprefix("./"), digest))
            elif not entry.isdir():
                raise SystemExit(f"{entry.name} is neither a file nor a folder")
    text = "".join(f"{digest}  {name}\n" for name, digest in sorted(lines, key=lambda line: line[0].encode()))
    print(hashlib.sha256(text.encode()).hexdigest())


if __name__ == "__main__":
    main()
