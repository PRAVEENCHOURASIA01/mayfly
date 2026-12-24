import json
import os
import re
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ARCH = sys.argv[1] if len(sys.argv) > 1 else "arm64"
IMAGES = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else ROOT / "out" / "images" / ARCH
BINARY = ROOT / "target" / "release" / "mayfly"
HOME = ROOT / "out" / "performance"
STARTS = 3
SETTLE = 15
IDLE = 20
CONNECT_LIMIT = 600
SCREEN_LIMIT_MS = 300
USABLE_LIMIT_S = 25
DOWNLOAD_LIMIT_MB = 1500
IDLE_LIMIT_PERCENT = 5
BURN_LIMIT_MS = 1000
failed = False


def report(what, good, detail):
    global failed
    failed |= not good
    print(f"{'PASS' if good else 'FAIL'}  {what}: {detail}", flush=True)


def environment(window):
    env = {**os.environ, "MAYFLY_HOME": str(HOME), "MAYFLY_TEST_KEYS": str(ROOT / "out" / "test-key.pub")}
    if not window:
        env["MAYFLY_TEST_HIDDEN"] = "1"
    return env


def processor_seconds(processes):
    rows = subprocess.run(["ps", "-o", "time=", "-p", ",".join(map(str, processes))], capture_output=True, text=True, check=True).stdout.split()
    total = 0
    for row in rows:
        days, _, clock = row.rpartition("-")
        value = 0
        for part in clock.split(":"):
            value = value * 60 + float(part)
        total += value + 86400 * int(days or 0)
    return total


def resident_mb(processes):
    rows = subprocess.run(["ps", "-o", "rss=", "-p", ",".join(map(str, processes))], capture_output=True, text=True, check=True).stdout.split()
    return sum(map(int, rows)) * 1024 / 1e6


class Session:
    def __init__(self, *words, window=False):
        self.env = environment(window)
        self.log = tempfile.TemporaryFile("w+")
        self.started = time.monotonic()
        self.process = subprocess.Popen([BINARY, "up", "--plain", *words], env=self.env, stdin=subprocess.DEVNULL, stdout=self.log, stderr=subprocess.STDOUT)

    def __enter__(self):
        return self

    def __exit__(self, *_):
        if self.process.poll() is None:
            self.process.terminate()
            self.process.wait(20)

    def wait(self, line, limit):
        while time.monotonic() - self.started < limit and self.process.poll() is None:
            self.log.seek(0)
            text = self.log.read()
            if re.search(line, text, re.M):
                return time.monotonic() - self.started
            time.sleep(0.02)
        self.log.seek(0)
        raise SystemExit(f"FAIL  waited {limit} s for {line}:\n{self.log.read()}")

    def processes(self):
        folder = json.loads((HOME / "session.json").read_text())["folder"]
        machines = subprocess.run(["pgrep", "-f", f"qemu-system.*{folder}"], capture_output=True, text=True, check=True).stdout.split()
        return [str(self.process.pid), *machines]

    def burn(self):
        started = time.monotonic()
        subprocess.run([BINARY, "burn"], env=self.env, check=True, capture_output=True)
        self.process.wait(10)
        whole = 1000 * (time.monotonic() - started)
        self.log.seek(0)
        return int(re.search(r"stopped in (\d+) ms", self.log.read()).group(1)), whole


def first_screen():
    sys.argv = ["console_test.py", ARCH, str(IMAGES)]
    sys.path.insert(0, str(ROOT / "scripts"))
    import console_test

    console_test.BINARY = BINARY
    console_test.WORK.mkdir(parents=True, exist_ok=True)
    line = console_test.first_screen().lines[0]
    times = [int(value) for value in re.search(r": ([\d ]+) ms in", line).group(1).split()]
    report(f"the dashboard is visible in under {SCREEN_LIMIT_MS} ms", max(times) < SCREEN_LIMIT_MS, f"{statistics.median(times):.0f} ms in the middle of {len(times)} starts, {max(times)} ms at most")


def starts():
    usable = []
    burns = []
    for _ in range(STARTS):
        with Session() as session:
            usable.append(session.wait(r"^Desktop: ready", 60))
            burns.append(session.burn())
    report(f"the desktop is usable within {USABLE_LIMIT_S} s, without the Tor network's part", max(usable) < USABLE_LIMIT_S, " ".join(f"{value:.1f}" for value in usable) + " s")
    return burns


def idle(session, label):
    time.sleep(SETTLE)
    processes = session.processes()
    before = processor_seconds(processes)
    started = time.monotonic()
    time.sleep(IDLE)
    used = 100 * (processor_seconds(processes) - before) / (time.monotonic() - started)
    whole = used / os.cpu_count()
    report(f"an idle session {label} uses under {IDLE_LIMIT_PERCENT}% of the processor", whole < IDLE_LIMIT_PERCENT, f"{used:.1f}% of one core, {whole:.2f}% of all {os.cpu_count()}")
    print(f"INFO  memory held by {len(processes)} processes: {resident_mb(processes):.0f} MB")


def download():
    parts = [IMAGES / f"{name}.{part}" for name in ("gateway", "desktop") for part in ("raw", "vmlinuz", "initrd")]
    total = (sum(part.stat().st_size for part in parts) + BINARY.stat().st_size) / 1e6
    report(f"the download is under {DOWNLOAD_LIMIT_MB} MB", total < DOWNLOAD_LIMIT_MB, f"{total:.0f} MB for {ARCH}, the program included")


def main():
    subprocess.run([ROOT / "scripts" / "test_home.sh", HOME, ARCH, IMAGES], check=True, capture_output=True)
    download()
    first_screen()
    burns = starts()
    for window in (False, True):
        with Session(window=window) as session:
            connected = session.wait(r"^Ready\.", CONNECT_LIMIT)
            print(f"INFO  connected through the Tor network after {connected:.1f} s, which depends on the relays")
            idle(session, "in its window" if window else "without a window")
            burns.append(session.burn())
    machines, commands = zip(*burns)
    report(f"a burn stops both machines in under {BURN_LIMIT_MS} ms", max(machines) < BURN_LIMIT_MS, " ".join(map(str, machines)) + " ms")
    report("the whole `mayfly burn` command is as quick", max(commands) < BURN_LIMIT_MS, " ".join(f"{value:.0f}" for value in commands) + " ms")
    raise SystemExit(failed)


if __name__ == "__main__":
    main()
