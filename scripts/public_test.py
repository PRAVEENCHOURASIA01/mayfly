import json
import os
import shlex
import subprocess
import sys
import tempfile
import time
from pathlib import Path

SITE = "https://praveenchourasia01.github.io/mayfly"
WINDOWS = os.name == "nt"
MAC = sys.platform == "darwin"
READY_LIMIT = 400
if WINDOWS:
    LOCAL = Path(os.environ["LOCALAPPDATA"])
    PROGRAM = LOCAL / "Programs" / "Mayfly" / "mayfly.exe"
    DATA = LOCAL / "mayfly"
else:
    PROGRAM = Path.home() / ".local" / "bin" / "mayfly"
    DATA = Path.home() / ("Library/Application Support/mayfly" if MAC else ".local/share/mayfly")
failed = False


def check(what, good, detail=""):
    global failed
    failed |= not good
    print(f"{'PASS' if good else 'FAIL'}  {what}: {detail}".rstrip(": "), flush=True)
    return good


def last(text):
    lines = [line.strip() for line in text.splitlines() if line.strip()]
    return lines[-1] if lines else "no output"


def install():
    if WINDOWS:
        command = ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", f"irm {SITE}/install.ps1 | iex"]
        answer = subprocess.run(command, input="y\n" * 8, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace", timeout=1500)
        return answer.returncode, answer.stdout
    import pty

    child, link = pty.fork()
    if child == 0:
        os.execvp("sh", ["sh", "-c", f"curl -fsSL {SITE}/install.sh | sh"])
    seen = b""
    answered = 0
    while True:
        try:
            part = os.read(link, 65536)
        except OSError:
            break
        if not part:
            break
        seen += part
        while seen.count(b"[y/N] ") > answered:
            answered += 1
            os.write(link, b"y\n")
    os.close(link)
    return os.waitstatus_to_exitcode(os.waitpid(child, 0)[1]), seen.decode(errors="replace")


def as_member(command):
    if sys.platform == "linux" and not os.access("/dev/kvm", os.W_OK):
        return ["sg", "kvm", "-c", shlex.join(map(str, command))]
    return command


def mayfly(*words, limit=400):
    answer = subprocess.run(as_member([PROGRAM, *words]), stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding="utf-8", errors="replace", timeout=limit)
    return answer.returncode, answer.stdout.strip()


def session():
    with tempfile.TemporaryFile("w+", encoding="utf-8") as log:
        process = subprocess.Popen(as_member([PROGRAM, "up", "--plain", "--lite"]), stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT)
        deadline = time.monotonic() + READY_LIMIT
        text = ""
        while time.monotonic() < deadline and process.poll() is None and "\nReady." not in text:
            time.sleep(0.5)
            log.seek(0)
            text = log.read()
        check("a session becomes ready", "\nReady." in text, next((line for line in text.splitlines() if line.startswith("Isolation")), text))
        code, text = mayfly("leaktest")
        check("leaktest passes", code == 0, last(text))
        code, text = mayfly("burn")
        check("burn ends it", code == 0 and process.wait(20) == 0, last(text))


def main():
    if len(sys.argv) != 2:
        raise SystemExit("usage: public_test.py <version>")
    version = sys.argv[1]
    if PROGRAM.exists() or DATA.exists():
        raise SystemExit("Mayfly is installed here already. This test needs a clean machine")
    if "CI" not in os.environ:
        raise SystemExit("this test installs QEMU and changes this user's groups, so it runs only on a CI machine")
    code, text = install()
    print(text, flush=True)
    if not check("the public command installs Mayfly", code == 0 and PROGRAM.exists(), f"exit {code}"):
        raise SystemExit(1)
    code, text = mayfly("--version")
    check("it is the current release", code == 0 and text.split()[-1:] == [version], text)
    code, text = mayfly("verify")
    check("the images verify", code == 0 and version in text, last(text))
    if MAC:
        print("SKIP  a session: this machine offers no hardware virtualization")
        code, text = mayfly("update", "--check", "--json", "--direct")
    else:
        code, text = mayfly("doctor")
        check("doctor finds what a session needs", code == 0, f"exit {code}")
        session()
        code, text = mayfly("update", "--check", "--json")
    start = text.find("{")
    report = json.loads(text[start : text.rfind("}") + 1]) if code == 0 and start >= 0 else {}
    check("update finds the same release", report.get("newest_version") == version and report.get("images_current") and report.get("program_current"), "through the Tor network" if report.get("through_tor") else last(text))
    code, text = mayfly("uninstall", "--yes")
    deadline = time.monotonic() + 15
    while (PROGRAM.exists() or DATA.exists()) and time.monotonic() < deadline:
        time.sleep(0.2)
    check("uninstall removes it", code == 0 and not PROGRAM.exists() and not DATA.exists(), last(text))
    raise SystemExit(failed)


if __name__ == "__main__":
    main()
