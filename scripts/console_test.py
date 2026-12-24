import json
import os
import pty
import re
import select
import shlex
import shutil
import struct
import subprocess
import sys
import termios
import time
from concurrent.futures import ThreadPoolExecutor
from fcntl import ioctl
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BINARY = ROOT / "target" / "debug" / "mayfly"
KEY = ROOT / "out" / "test-key.pub"
WORK = ROOT / "out" / "console"
COLOR = re.compile(r"\x1b\[[0-9;:]*m")
FIRST_SCREEN_LIMIT_MS = 300
READY_LIMIT = 100
MACHINE = "arm64" if os.uname().machine in ("arm64", "aarch64") else "x86-64"
ARCH = sys.argv[1] if len(sys.argv) > 1 else MACHINE
IMAGES = sys.argv[2] if len(sys.argv) > 2 else str(ROOT / "out" / "images" / ARCH)


def size(amount):
    if amount < 1000:
        return f"{amount} B"
    for unit in ("KB", "MB", "GB", "TB"):
        amount /= 1000
        if amount < 999.5:
            break
    return f"{amount:.1f} {unit}"


def alive(process):
    try:
        os.kill(process, 0)
    except ProcessLookupError:
        return False
    return True


def words(screen):
    return " ".join(re.sub("[│┌┐└┘─]", " ", screen).split())


def prepare(home):
    subprocess.run([ROOT / "scripts" / "test_home.sh", home, ARCH, IMAGES], check=True, capture_output=True)


class Checks:
    def __init__(self, name):
        self.name = name
        self.lines = []
        self.failed = False

    def check(self, what, good, detail=""):
        self.failed |= not good
        self.lines.append(f"{'PASS' if good else 'FAIL'}  {self.name}, {what}: {detail}".rstrip(": "))


class Terminal:
    def __init__(self, name, words, extra=None):
        self.name = name
        self.home = WORK / name
        prepare(self.home)
        self.env = {
            "MAYFLY_HOME": str(self.home),
            "MAYFLY_TEST_KEYS": str(KEY),
            "MAYFLY_TEST_HIDDEN": "1",
            "COLORTERM": "truecolor",
            **(extra or {}),
        }
        command = ["env", *(f"{key}={value}" for key, value in self.env.items()), str(BINARY), "up", "--lite", *words]
        self.tmux("-f", "/dev/null", "new-session", "-d", "-x", "80", "-y", "24", "sleep 600")
        self.tmux("set-option", "-g", "remain-on-exit", "on")
        self.tmux("set-option", "-g", "status", "off")
        self.tmux("set-option", "-g", "window-size", "manual")
        self.tmux("resize-window", "-x", "80", "-y", "24")
        self.code = self.home / "exit-code"
        self.tmux("respawn-pane", "-k", f"{shlex.join(command)}; echo $? >{shlex.quote(str(self.code))}")

    def tmux(self, *words):
        command = ["tmux", "-L", self.name, *words]
        env = {**os.environ, "TMUX_TMPDIR": str(WORK)}
        return subprocess.run(command, env=env, capture_output=True, text=True).stdout

    def screen(self, *words):
        return self.tmux("capture-pane", "-p", *words)

    def press(self, *keys):
        self.tmux("send-keys", *keys)

    def status(self):
        answer = subprocess.run([BINARY, "status", "--json"], env={**os.environ, **self.env}, capture_output=True, text=True)
        return json.loads(answer.stdout) if answer.returncode == 0 else None

    def wait(self, wanted, limit, *part):
        deadline = time.monotonic() + limit
        while time.monotonic() < deadline:
            screen = self.screen(*part)
            if wanted(screen):
                return screen
            time.sleep(0.05)
        raise TimeoutError(f"{self.name} waited {limit} s in vain. The screen was:\n{self.screen()}")

    def ended(self, limit):
        deadline = time.monotonic() + limit
        while time.monotonic() < deadline:
            text = self.code.read_text() if self.code.exists() else ""
            if text.endswith("\n"):
                return int(text)
            time.sleep(0.002)
        return None

    def program(self):
        shell = self.tmux("display-message", "-p", "#{pane_pid}").strip()
        return int(subprocess.run(["pgrep", "-P", shell, "-x", "mayfly"], capture_output=True, text=True, check=True).stdout)

    def machines(self):
        record = self.home / "session.json"
        folder = json.loads(record.read_text())["folder"]
        return lambda: subprocess.run(["pgrep", "-f", folder], capture_output=True, text=True).stdout.split()

    def close(self):
        if self.status() is not None:
            subprocess.run([BINARY, "burn"], env={**os.environ, **self.env}, capture_output=True)
        self.tmux("kill-server")
        shutil.rmtree(self.home, ignore_errors=True)


def expected(status):
    circuit = status["circuit"]
    facts = {f"relay {index + 1}": f"{relay['country']:<3}{relay['name'][:20]}" for index, relay in enumerate(circuit)}
    closed = [f for f in status["isolation"].get("findings", []) if not f["control"] and f["reply"] == "silent"]
    traffic = status["traffic"]
    return {
        **facts,
        "isolation": f"SEALED      {len(closed)} paths shut",
        "images": f"VERIFIED    in {status['release']['checked_in_ms']} ms",
        "memory": "LOCKED      not in swap" if status["memory_lock"]["state"] == "locked" else "NOT LOCKED  enter for why",
        "gateway": f"READY       {status['gateway']['memory_used_mib']}/{status['gateway']['memory_mib']} MiB",
        "desktop": f"READY       {status['desktop']['memory_used_mib']}/{status['desktop']['memory_mib']} MiB",
        "tor": f"{status['tor']['percent']}%",
        "received": f"in {size(traffic['received_per_second'])}/s",
        "sent": f"out {size(traffic['sent_per_second'])}/s",
        "accelerator": status["acceleration"],
        "stage": status["stage"].upper(),
    }


def compare(terminal, checks, title):
    missing = {}
    seen = {}
    deadline = time.monotonic() + 12
    while time.monotonic() < deadline:
        before = terminal.status()
        screen = terminal.screen()
        after = terminal.status()
        if before is None or after is None or not before["circuit"]:
            time.sleep(0.1)
            continue
        facts = expected(before)
        if facts == expected(after):
            for name, text in facts.items():
                (seen if text in screen else missing)[name] = text
            if not set(facts) - set(seen):
                missing = {}
                break
            missing = {name: text for name, text in missing.items() if name not in seen}
        time.sleep(0.1)
    checks.check(f"{title} equals `mayfly status --json`", bool(seen) and not missing, f"{len(seen)} values" if not missing else f"missing {missing}\n{terminal.screen()}")


def passed_at(screen):
    return set(re.findall(r"(\d\d:\d\d:\d\d)  Isolation: passed", screen))


def whole_life(checks):
    terminal = Terminal("life", [])
    try:
        boot = terminal.wait(lambda s: "STARTING" in s and "Desktop: started" in s, 20)
        checks.check("the first screen shows the start", "checks" in boot and "Not independently audited" in boot)
        before = terminal.status()
        percent = re.search(r"tor +(\d+)%", terminal.screen())
        after = terminal.status()
        shown = int(percent.group(1)) if percent else -1
        checks.check("the Tor percentage is the real one", before["tor"]["percent"] <= shown <= after["tor"]["percent"], f"{shown}%")
        terminal.wait(lambda s: "new identity" in s, READY_LIMIT)
        compare(terminal, checks, "the dashboard at 80 by 24")
        lines = terminal.screen().rstrip("\n").split("\n")
        checks.check("it fills 80 by 24 and no more", len(lines) == 24 and max(map(len, lines)) <= 80, f"{len(lines)} lines")
        (WORK / "dashboard.txt").write_text(terminal.screen())
        terminal.press("Enter")
        page = terminal.wait(lambda s: "Its signature and hashes" in words(s), 3)
        checks.check("enter opens the evidence", "connections to itself" in words(page))
        terminal.press("Escape")
        probes = passed_at(terminal.wait(lambda s: "┌ log" in s, 3))
        terminal.press("L")
        terminal.wait(lambda s: passed_at(s) - probes, 25)
        checks.check("L runs the leak test", True)
        old = terminal.machines()()
        terminal.press("n")
        terminal.wait(lambda s: "Unsaved work in it will be lost" in words(s), 3)
        terminal.press("y")
        terminal.wait(lambda s: "REBUILDING" in s, 5)
        terminal.wait(lambda s: "mayfly  READY" in s, 40)
        new = terminal.machines()()
        checks.check("n replaces only the desktop", len(set(old) & set(new)) == 1 and len(new) == 2, f"{len(set(new) - set(old))} new machine")
        compare(terminal, checks, "the dashboard after a new identity")
        machines = terminal.machines()
        terminal.press("q")
        terminal.wait(lambda s: "Burn it?" in s, 3)
        started = time.monotonic()
        terminal.press("y")
        while machines():
            time.sleep(0.005)
        gone = time.monotonic() - started
        code = terminal.ended(5)
        over = time.monotonic() - started
        checks.check("the machines die before the animation ends", gone < over and code == 0, f"machines gone after {gone * 1000:.0f} ms, program ended after {over * 1000:.0f} ms, exit {code}")
        terminal.wait(lambda s: "Both machines stopped in" in words(s), 3, "-S", "-")
        checks.check("the last line stays in the terminal", True)
    finally:
        terminal.close()


def quiet_life(checks):
    terminal = Terminal("quiet", ["--no-anim"], {"NO_COLOR": "1"})
    try:
        terminal.wait(lambda s: "new identity" in s, READY_LIMIT)
        codes = {part for code in COLOR.findall(terminal.screen("-e")) for part in code[2:-1].split(";")}
        colors = {code for code in codes if code.isdigit() and 30 <= int(code) <= 107 and code not in ("39", "49")}
        checks.check("no color code is sent", not colors, f"styles used: {' '.join(sorted(codes - {''}))}")
        compare(terminal, checks, "the dashboard")
        terminal.tmux("resize-window", "-x", "60", "-y", "20")
        terminal.wait(lambda s: "60 by 20" in words(s), 3)
        checks.check("a small window says what it needs", terminal.status()["stage"] == "ready", "the session went on")
        terminal.tmux("resize-window", "-x", "132", "-y", "40")
        terminal.wait(lambda s: "new identity" in s and "SEALED" in s, 3)
        checks.check("a large window works", True, "132 by 40")
        machines = terminal.machines()
        terminal.press("C-c")
        terminal.wait(lambda s: "Burn it?" in s, 3)
        checks.check("one ctrl+c only asks", len(machines()) == 2)
        started = time.monotonic()
        terminal.press("C-c")
        code = terminal.ended(5)
        took = time.monotonic() - started
        checks.check("a second one burns, without an animation", code == 0 and not machines() and took < 0.5, f"program ended after {took * 1000:.0f} ms")
    finally:
        terminal.close()


def closed_window(checks):
    terminal = Terminal("closed", ["--theme", "dawn"])
    try:
        terminal.wait(lambda s: "Desktop: ready" in s and "dawn" in s, 60)
        machines = terminal.machines()
        running = len(machines())
        program = terminal.program()
        started = time.monotonic()
        terminal.tmux("kill-server")
        while machines() and time.monotonic() - started < 5:
            time.sleep(0.005)
        took = time.monotonic() - started
        checks.check("both machines die with it", running == 2 and not machines(), f"after {took * 1000:.0f} ms")
        while alive(program) and time.monotonic() - started < 5:
            time.sleep(0.005)
        took = time.monotonic() - started
        checks.check("the program ends too", not alive(program), f"after {took * 1000:.0f} ms")
        checks.check("the session folder is gone", not (terminal.home / "session.json").exists())
    finally:
        terminal.close()


def first_screen():
    checks = Checks("speed")
    home = WORK / "speed"
    prepare(home)
    env = {**os.environ, "MAYFLY_HOME": str(home), "MAYFLY_TEST_KEYS": str(KEY), "MAYFLY_TEST_HIDDEN": "1", "TERM": "xterm-256color"}
    subprocess.run([BINARY, "--version"], check=True, capture_output=True)
    times = []
    for _ in range(5):
        started = time.monotonic()
        child, link = pty.fork()
        if child == 0:
            ioctl(0, termios.TIOCSWINSZ, struct.pack("HHHH", 24, 80, 0, 0))
            os.execve(BINARY, [str(BINARY), "up", "--lite", "--no-anim"], env)
        seen = b""
        while b"checks" not in seen and time.monotonic() - started < 5:
            if select.select([link], [], [], 0.5)[0]:
                seen += os.read(link, 65536)
        times.append((time.monotonic() - started) * 1000)
        subprocess.run([BINARY, "burn"], env=env, capture_output=True)
        while select.select([link], [], [], 2)[0]:
            try:
                if not os.read(link, 65536):
                    break
            except OSError:
                break
        os.close(link)
        os.waitpid(child, 0)
    shutil.rmtree(home, ignore_errors=True)
    shown = " ".join(f"{value:.0f}" for value in times)
    checks.check(f"the dashboard is visible in under {FIRST_SCREEN_LIMIT_MS} ms", max(times) < FIRST_SCREEN_LIMIT_MS, f"{shown} ms in five starts")
    return checks


PARTS = {"dashboard": whole_life, "--no-anim with NO_COLOR": quiet_life, "closed window": closed_window}


def main():
    WORK.mkdir(parents=True, exist_ok=True)
    outcomes = [first_screen(), *map(Checks, PARTS)]
    with ThreadPoolExecutor() as lanes:
        running = [lanes.submit(PARTS[checks.name], checks) for checks in outcomes[1:]]
    for checks, lane in zip(outcomes[1:], running):
        problem = lane.exception()
        if problem:
            checks.check(type(problem).__name__, False, str(problem))
    for outcome in outcomes:
        print("\n".join(outcome.lines))
    raise SystemExit(any(outcome.failed for outcome in outcomes))


if __name__ == "__main__":
    main()
