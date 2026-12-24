import faulthandler
import json
import os
import re
import socket
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SUFFIX = ".exe" if os.name == "nt" else ""
BINARY = ROOT / "target" / "debug" / f"mayfly{SUFFIX}"
ARCH = sys.argv[1]
HOME = Path(sys.argv[2]).resolve()
KEY = ROOT / "out" / "test-key.pub"
READY_LIMIT = 360
WHOLE_LIMIT = 1200
HELPER_LIMIT = 60
ENV = {**os.environ, "MAYFLY_HOME": str(HOME), "MAYFLY_TEST_KEYS": str(KEY), "MAYFLY_TEST_HIDDEN": "1"}
WITH_WINDOW = {key: value for key, value in ENV.items() if key != "MAYFLY_TEST_HIDDEN" or sys.platform == "darwin"}
MACHINE = "qemu-system-x86_64" if ARCH == "x86-64" else "qemu-system-aarch64"
failed = False


def check(what, good, detail=""):
    global failed
    failed |= not good
    print(f"{'PASS' if good else 'FAIL'}  {what}: {detail}".rstrip(": "), flush=True)
    return good


def mayfly(*words, limit=120):
    with tempfile.TemporaryFile("w+", encoding="utf-8", errors="replace") as log:
        process = subprocess.Popen([BINARY, *words], env=ENV, stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT)
        try:
            code = process.wait(limit)
        except subprocess.TimeoutExpired:
            process.kill()
            code = None
        log.seek(0)
        text = log.read().strip()
    return code, text if code is not None else f"{text}\nmayfly {' '.join(words)} did not end within {limit} s".strip()


def helper(*command):
    return subprocess.run(command, capture_output=True, text=True, timeout=HELPER_LIMIT).stdout


def give_up():
    print(f"FAIL  the test ends within {WHOLE_LIMIT} s: it is stuck here", flush=True)
    faulthandler.dump_traceback(file=sys.stdout, all_threads=True)
    if os.name == "nt":
        script = "Get-CimInstance Win32_Process | Where-Object Name -match 'mayfly|qemu|curl|powershell|tasklist' | Format-List Name,ProcessId,ParentProcessId,CreationDate,ThreadCount,CommandLine"
        print(helper("powershell", "-NoProfile", "-Command", script), flush=True)
    else:
        print(helper("ps", "-Ao", "pid,ppid,stat,etime,command"), flush=True)
    os._exit(1)


def last(text):
    return text.splitlines()[-1] if text else "no output"


def status():
    code, text = mayfly("status", "--json")
    return json.loads(text) if code == 0 else None


def processes(name):
    if os.name == "nt":
        rows = helper("tasklist", "/FI", f"IMAGENAME eq {name}.exe", "/FO", "CSV", "/NH").splitlines()
        return [row.split('","')[1] for row in rows if name in row]
    return helper("pgrep", "-x", name).split()


def machines():
    return len(processes(MACHINE))


def open_ports(owners):
    if os.name == "nt":
        script = "@(Get-NetTCPConnection -State Listen; Get-NetUDPEndpoint) | ForEach-Object { '{0} {1}' -f $_.OwningProcess, $_.LocalPort }"
        rows = helper("powershell", "-NoProfile", "-Command", script)
        return [row for row in rows.splitlines() if row.split(" ")[0] in owners]
    if sys.platform == "darwin":
        return helper("lsof", "-nP", "-a", "-p", ",".join(owners), "-iTCP", "-sTCP:LISTEN").splitlines()[1:]
    rows = helper("ss", "-Hlntup")
    return [row for row in rows.splitlines() if set(re.findall(r"pid=(\d+)", row)) & set(owners)]


def gone(limit=10):
    started = time.monotonic()
    while machines():
        if time.monotonic() - started > limit:
            return None
        time.sleep(0.02)
    return (time.monotonic() - started) * 1000


class Session:
    def __init__(self, *words, env=ENV):
        self.log = tempfile.TemporaryFile("w+", encoding="utf-8")
        self.process = subprocess.Popen([BINARY, "up", "--plain", "--lite", *words], env=env, stdin=subprocess.DEVNULL, stdout=self.log, stderr=subprocess.STDOUT)

    def text(self):
        self.log.flush()
        self.log.seek(0)
        return self.log.read()

    def ready(self):
        deadline = time.monotonic() + READY_LIMIT
        while time.monotonic() < deadline and self.process.poll() is None:
            state = status()
            if state and state["stage"] == "ready" and state["circuit"]:
                return state
            time.sleep(0.5)
        return None


def first_session():
    session = Session()
    state = session.ready()
    if not check("a session becomes ready", state is not None, f"with {state['acceleration']}" if state else f"\n{session.text()}"):
        session.process.kill()
        return
    print(session.text(), flush=True)
    check("the circuit has three relays", len(state["circuit"]) == 3, " > ".join(relay["country"] for relay in state["circuit"]))
    check("the desktop is isolated", state["isolation"]["result"] == "passed", f"{len(state['isolation'].get('findings', []))} probes")
    with socket.create_server(("127.0.0.1", 0)):
        check("control, an open port is found", len(open_ports([str(os.getpid())])) == 1)
    ports = open_ports([*processes(MACHINE), *processes("mayfly")])
    check("Mayfly and its machines open no port on this computer", not ports, " ".join(ports))
    code, text = mayfly("leaktest")
    check("leaktest passes", code == 0, f"exit {code}, {len(text.splitlines())} lines")
    code, text = mayfly("newid", "--yes")
    check("newid replaces the desktop", code == 0 and machines() == 2, last(text))
    code, text = mayfly("burn")
    left = gone()
    check("burn stops both machines", code == 0 and left is not None, last(text))
    check("the program ends", session.process.wait(20) == 0, last(session.text()))


def forced_quit():
    session = Session("--bridge", "obfs4", env=WITH_WINDOW)
    state = session.ready()
    if not check("a session with obfs4 bridges becomes ready", state is not None, state["bridge"] if state else f"\n{session.text()}"):
        session.process.kill()
        return
    session.process.kill()
    left = gone()
    check("both machines die with a killed program", left is not None, "still running" if left is None else f"after {left:.0f} ms")
    session = Session()
    deadline = time.monotonic() + 30
    while "did not end cleanly" not in session.text() and time.monotonic() < deadline:
        time.sleep(0.1)
    warning = next((line for line in session.text().splitlines() if "did not end cleanly" in line), "no warning")
    check("the next start cleans up", "did not end cleanly" in warning, warning)
    mayfly("burn")
    check("no machine is left", gone() is not None)


def main():
    watch = threading.Timer(WHOLE_LIMIT, give_up)
    watch.daemon = True
    watch.start()
    code, text = mayfly("doctor")
    print(text, flush=True)
    check("doctor finds what a session needs", code in (0, 3), f"exit {code}")
    code, text = mayfly("verify")
    check("the images verify", code == 0, last(text))
    code, text = mayfly("update", "--check", limit=240)
    check("update asks the release page through the gateway", "no published release" in text, f"exit {code}, {last(text)}")
    first_session()
    forced_quit()
    raise SystemExit(failed)


if __name__ == "__main__":
    main()
