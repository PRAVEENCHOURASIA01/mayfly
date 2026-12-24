import mmap
import os
import platform
import subprocess
import sys
import tempfile
from pathlib import Path

HOME = Path.home()


def own_places(root):
    return [
        root / "out" / "images",
        root / "out" / "signed",
        HOME / "Library" / "Application Support" / "mayfly",
        HOME / ".local" / "share" / "mayfly",
        HOME / ".local" / "state" / "mayfly",
    ]


def shared_places():
    shared = [Path(tempfile.gettempdir()), Path("/tmp"), Path("/var/tmp"), Path("/var/log")]
    if platform.system() == "Darwin":
        return shared + [
            HOME / "Library" / "Logs",
            HOME / "Library" / "Saved Application State",
            Path("/Library/Logs"),
        ]
    return shared + [HOME / ".local" / "state", HOME / ".cache"]


def swap_files():
    if platform.system() == "Darwin":
        return [Path("/private/var/vm/swapfile0"), Path("/private/var/vm/sleepimage")]
    lines = Path("/proc/swaps").read_text().splitlines()[1:]
    return [Path(line.split()[0]) for line in lines]


def shown(place):
    return str(place).replace(str(HOME), "~")


def forms(marker):
    return [marker.encode(), marker.encode("utf-16-le")]


class Search:
    def __init__(self, markers):
        self.wanted = [(marker, form) for marker in markers for form in forms(marker)]
        self.found = []
        self.files = self.bytes = self.unchanged = 0
        self.denied = []

    def data(self, label, content):
        for marker, form in self.wanted:
            if content.find(form) != -1:
                self.found.append((marker, str(label)))

    def file(self, path, since):
        try:
            facts = path.stat()
            size = facts.st_size
            if not size:
                return
            if max(facts.st_mtime, facts.st_ctime) < since:
                self.unchanged += 1
                return
            with path.open("rb") as handle, mmap.mmap(handle.fileno(), 0, access=mmap.ACCESS_READ) as content:
                self.data(path, content)
            self.files += 1
            self.bytes += size
        except FileNotFoundError:
            return
        except (OSError, ValueError) as problem:
            self.denied.append(f"{path} ({problem.__class__.__name__})")

    def folder(self, folder, since=0):
        def refused(problem):
            self.denied.append(f"{problem.filename} ({problem.__class__.__name__})")

        for parent, _, names in os.walk(folder, onerror=refused):
            for name in names:
                path = Path(parent, name)
                self.data(path, os.fsencode(name))
                if path.is_file() and not path.is_symlink():
                    self.file(path, since)


def system_log(search):
    if platform.system() == "Darwin":
        command = ["log", "show", "--last", "4m", "--info", "--debug", "--style", "compact"]
    else:
        command = ["journalctl", "--since", "-4min", "--no-pager"]
    try:
        output = subprocess.run(command, capture_output=True, timeout=50, check=True).stdout
    except (OSError, subprocess.SubprocessError) as problem:
        return f"NOT SEARCHED  system log ({problem.__class__.__name__})"
    search.data("system log", output)
    return f"SEARCHED  system log, last 4 minutes, {len(output)} bytes"


def control(folder):
    text = f"mfcontrol{os.urandom(12).hex()}"
    search = Search([text])
    with tempfile.TemporaryDirectory(dir=folder) as scratch:
        Path(scratch, "narrow").write_bytes(b"x" * 5000 + text.encode())
        Path(scratch, "wide").write_bytes(b"x" * 5001 + text.encode("utf-16-le"))
        search.folder(scratch)
    return len(search.found) == 2


def main():
    root = Path(__file__).resolve().parent.parent
    since = float(sys.argv[1])
    markers = sys.stdin.read().split()
    if not markers:
        raise SystemExit("no markers were given")
    if not control(tempfile.gettempdir()):
        raise SystemExit("FAIL  the search did not find its own control marker")
    print("PASS  control, the search finds a marker left on purpose, in two encodings")
    search = Search(markers)
    seen = set()
    homes = [Path(name) for name in sys.argv[2:]]
    jobs = [(place, 0) for place in homes + own_places(root)] + [(place, since) for place in shared_places()]
    for place, oldest in jobs:
        real = place.resolve()
        if not place.exists():
            print(f"ABSENT  {shown(place)}")
            continue
        if real in seen:
            continue
        seen.add(real)
        files, size, unchanged = search.files, search.bytes, search.unchanged
        search.folder(real, oldest)
        print(
            f"SEARCHED  {shown(place)}: {search.files - files} files, {search.bytes - size} bytes, "
            f"{search.unchanged - unchanged} files older than the test skipped"
        )
    for swap in swap_files():
        before = len(search.denied)
        if swap.exists():
            search.file(swap, 0)
            state = "NOT SEARCHED" if len(search.denied) > before else "SEARCHED"
            print(f"{state}  {swap}")
        else:
            print(f"ABSENT OR HIDDEN  {swap}")
    print(system_log(search))
    record = root / "out" / "marker" / "not-readable.txt"
    record.parent.mkdir(parents=True, exist_ok=True)
    record.write_text("\n".join(search.denied) + "\n")
    print(f"NOT SEARCHED  {len(search.denied)} paths that this user may not read, listed in {record.relative_to(root)}")
    for marker, place in search.found:
        print(f"FAIL  marker {markers.index(marker) + 1} is in {shown(place)}")
    if search.found:
        raise SystemExit(1)
    print(f"PASS  test 4, {len(markers)} markers are in none of the {search.files} files searched")


if __name__ == "__main__":
    main()
