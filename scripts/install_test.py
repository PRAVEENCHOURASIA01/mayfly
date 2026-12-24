import hashlib
import os
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WINDOWS = os.name == "nt"
SUFFIX = ".exe" if WINDOWS else ""
ARCH = sys.argv[1]
IMAGES = Path(sys.argv[2]).resolve()
BINARY = ROOT / "target" / "debug" / f"mayfly{SUFFIX}"
KEY = ROOT / "out" / "test-key"
WORK = ROOT / "out" / "install"
PERSON = WORK / "a person"
SERVED = WORK / "served"
REQUESTS = WORK / "requests.txt"
FIRST = "0.1.0-one"
SECOND = "0.1.0-two"
READY_LIMIT = 360
if WINDOWS:
    TARGET = "x86_64-pc-windows-msvc"
    DATA = PERSON / "mayfly"
    PROGRAM = PERSON / "Programs" / "Mayfly" / "mayfly.exe"
elif sys.platform == "darwin":
    TARGET = "aarch64-apple-darwin"
    DATA = PERSON / "Library" / "Application Support" / "mayfly"
    PROGRAM = PERSON / ".local" / "bin" / "mayfly"
else:
    TARGET = "x86_64-unknown-linux-musl" if ARCH == "x86-64" else "aarch64-unknown-linux-musl"
    DATA = PERSON / ".local" / "share" / "mayfly"
    PROGRAM = PERSON / ".local" / "bin" / "mayfly"
MANIFEST = SERVED / "latest" / "download" / f"{ARCH}-manifest.json"
PART = SERVED / "download" / f"v{FIRST}" / f"{ARCH}-mayfly-{TARGET}{SUFFIX}"
failed = False


def check(what, good, detail=""):
    global failed
    failed |= not good
    print(f"{'PASS' if good else 'FAIL'}  {what}: {detail}".rstrip(": "), flush=True)
    return good


def last(text):
    lines = [line for line in text.splitlines() if line.strip()]
    return lines[-1].strip() if lines else "no output"


def release(name, serial, version, program=BINARY):
    folder = WORK / name
    words = ["scripts/test_release.sh", folder.as_posix(), ARCH, IMAGES.as_posix(), str(serial), version, program.as_posix(), TARGET]
    subprocess.run([shutil.which("sh"), *words], cwd=ROOT, check=True)
    return folder


def publish(folder):
    for name in ("latest", "download"):
        shutil.rmtree(SERVED / name, ignore_errors=True)
        shutil.move(folder / name, SERVED / name)


def serve():
    port = WORK / "port"
    REQUESTS.touch()
    command = [sys.executable, "-I", ROOT / "scripts" / "release_server.py", SERVED, REQUESTS, port]
    server = subprocess.Popen(command, stdin=subprocess.DEVNULL)
    while not port.exists() or not port.read_text():
        time.sleep(0.02)
    return server, f"http://127.0.0.1:{port.read_text()}"


def environment(address):
    env = {key: value for key, value in os.environ.items() if not key.startswith(("MAYFLY_", "XDG_DATA"))}
    env.update(MAYFLY_TEST_KEYS=f"{KEY}.pub", MAYFLY_TEST_RELEASES=address, MAYFLY_TEST_HIDDEN="1")
    env["LOCALAPPDATA" if WINDOWS else "HOME"] = str(PERSON)
    return env


def files():
    return {str(path.relative_to(PERSON)): path.stat().st_mtime_ns for path in PERSON.rglob("*") if not path.is_dir()}


def requests():
    return [line for line in REQUESTS.read_text().splitlines() if "/install." not in line]


def as_member(command):
    if sys.platform == "linux" and not os.access("/dev/kvm", os.W_OK):
        return ["sg", "kvm", "-c", shlex.join(map(str, command))]
    return command


class Person:
    def __init__(self, address):
        self.address = address
        self.env = environment(address)

    def install(self, *options):
        if WINDOWS:
            fetch = f"& ([scriptblock]::Create((Invoke-RestMethod {self.address}/install.ps1))) {' '.join(options)}"
            command = ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", fetch]
        else:
            command = ["sh", "-c", f"curl -fsSL {self.address}/install.sh | sh -s -- {' '.join(options)}"]
        answer = subprocess.run(command, env=self.env, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace", start_new_session=True, timeout=600)
        return answer.returncode, answer.stdout

    def public_command(self):
        if WINDOWS:
            command = ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", f"irm {self.address}/install.ps1 | iex; \"strict: $ErrorActionPreference\""]
            answer = subprocess.run(command, env=self.env, input="y\n" * 8, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace", timeout=900)
            return answer.returncode, answer.stdout
        return self.at_a_terminal(f"curl -fsSL {self.address}/install.sh | sh")

    def at_a_terminal(self, command):
        import pty

        child, link = pty.fork()
        if child == 0:
            os.execvpe("sh", ["sh", "-c", command], self.env)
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

    def mayfly(self, *words, limit=120):
        answer = subprocess.run(as_member([PROGRAM, *words]), env=self.env, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding="utf-8", errors="replace", timeout=limit)
        return answer.returncode, answer.stdout.strip()


def user_path():
    if not WINDOWS:
        return ""
    script = "[Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment').GetValue('Path', '', 'DoNotExpandEnvironmentNames')"
    return subprocess.run(["powershell", "-NoProfile", "-Command", script], capture_output=True, text=True).stdout.strip()


def refusals(person):
    code, text = person.install("-DryRun" if WINDOWS else "--dry-run")
    check("a dry run explains itself", code == 0 and "nothing was changed" in text, last(text))
    check("a dry run downloads and changes nothing", not requests() and not files(), f"{len(requests())} requests, {len(files())} files")
    if not WINDOWS:
        code, text = person.install()
        check("without a terminal it asks for --yes and does nothing", code == 1 and "--yes" in text and not files(), last(text))
    yes = ("-Yes", "-NoImages") if WINDOWS else ("--yes", "--no-images")
    good = MANIFEST.read_bytes()
    MANIFEST.write_bytes(good + b" ")
    code, text = person.install(*yes)
    check("a changed manifest is refused", code == 1 and "not signed" in text and not files(), last(text) if not WINDOWS else f"exit {code}")
    MANIFEST.write_bytes(good)
    signature = MANIFEST.with_name(MANIFEST.name + ".sig")
    right = signature.read_bytes()
    stranger = WORK / "stranger"
    subprocess.run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", stranger], check=True)
    signature.unlink()
    subprocess.run(["ssh-keygen", "-q", "-Y", "sign", "-f", stranger, "-n", "mayfly-release", MANIFEST], check=True, capture_output=True)
    code, text = person.install(*yes)
    check("a manifest signed by another key is refused", code == 1 and "not signed" in text and not files(), f"exit {code}")
    signature.write_bytes(right)
    program = PART.read_bytes()
    PART.write_bytes(program[:-1] + bytes([program[-1] ^ 1]))
    code, text = person.install(*yes)
    check("a program with one changed bit is refused", code == 1 and "does not match" in text and not PROGRAM.exists(), f"exit {code}, {next((line for line in text.splitlines() if 'install.' in line), text)}")
    PART.write_bytes(program)


def installation(person):
    code, text = person.public_command()
    print(re.sub(r"[^\n]*\r(?!\n)", "", text), flush=True)
    if not check("the public command installs Mayfly", code == 0 and PROGRAM.exists(), f"exit {code}"):
        raise SystemExit(1)
    check("the program is the one in the release", hashlib.sha256(PROGRAM.read_bytes()).digest() == hashlib.sha256(PART.read_bytes()).digest())
    if WINDOWS:
        check("the installer leaves the PowerShell session as it was", "strict: Continue" in text)
        check("the program is on the PATH", str(PROGRAM.parent) in user_path().split(";"))
    else:
        found = subprocess.run(["man", "-M", PERSON / ".local" / "share" / "man", "-w", "mayfly-up"], capture_output=True, text=True).stdout.strip()
        check("the manual pages are found", found.endswith("mayfly-up.1"))
    before = files()
    REQUESTS.write_text("")
    code, text = person.install("-Yes" if WINDOWS else "--yes")
    again = requests()
    check("a second run is safe and downloads only the signed manifest", code == 0 and files() == before and len(again) == 2, f"exit {code}, {len(again)} requests")
    code, text = person.mayfly("verify")
    check("the installed images verify", code == 0 and FIRST in text, last(text))
    code, text = person.mayfly("doctor")
    check("doctor finds what a session needs", code == 0, f"exit {code}, {last(text)}")


def session(person):
    with tempfile.TemporaryFile("w+", encoding="utf-8") as log:
        process = subprocess.Popen(as_member([PROGRAM, "up", "--plain", "--lite"]), env=person.env, stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT)
        deadline = time.monotonic() + READY_LIMIT
        text = ""
        while time.monotonic() < deadline and process.poll() is None and "\nReady." not in text:
            time.sleep(0.25)
            log.seek(0)
            text = log.read()
        check("the installed program starts a session", "\nReady." in text, next((line for line in text.splitlines() if line.startswith("Isolation")), text))
        code, burned = person.mayfly("burn")
        check("and burns it", code == 0 and process.wait(20) == 0, last(burned))


def update(person, second):
    signature = MANIFEST.with_name(MANIFEST.name + ".sig")
    older = MANIFEST.read_bytes(), signature.read_bytes()
    publish(second)
    code, text = person.mayfly("update", "--direct", limit=300)
    check("update installs the next release", code == 0, last(text))
    code, text = person.mayfly("verify")
    check("the new images verify", code == 0 and SECOND in text, last(text))
    newer = MANIFEST.read_bytes(), signature.read_bytes()
    before = files()
    MANIFEST.write_bytes(older[0])
    signature.write_bytes(older[1])
    code, text = person.install("-Yes" if WINDOWS else "--yes")
    refusal = next((line for line in text.splitlines() if "older" in line), last(text))
    check("the installer refuses to go back to an older signed release", code == 1 and "older" in text and files() == before, f"exit {code}, {refusal}")
    MANIFEST.write_bytes(newer[0])
    signature.write_bytes(newer[1])


def removal(person, path_before):
    before = files()
    code, text = person.mayfly("uninstall", "--dry-run")
    check("uninstall --dry-run removes nothing", code == 0 and files() == before)
    code, text = person.mayfly("uninstall", "--yes")
    deadline = time.monotonic() + 15
    while (files() or user_path() != path_before) and time.monotonic() < deadline:
        time.sleep(0.2)
    check("uninstall removes every file", code == 0 and not files(), " ".join(files()) or last(text))
    if WINDOWS:
        path_after = user_path()
        check("the PATH is as it was before", path_after == path_before, "" if path_after == path_before else f"{path_before!r} became {path_after!r}")


def main():
    shutil.rmtree(WORK, ignore_errors=True)
    PERSON.mkdir(parents=True)
    SERVED.mkdir()
    if not KEY.exists():
        subprocess.run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-C", "throwaway-test-key", "-f", KEY], check=True)
    with ThreadPoolExecutor() as lanes:
        first, second = lanes.map(lambda words: release(*words), (("one", 1, FIRST), ("two", 2, SECOND)))
    publish(first)
    server, address = serve()
    try:
        subprocess.run([sys.executable, "-I", ROOT / "scripts" / "make_installers.py", f"{KEY}.pub", SERVED, address], check=True)
        person = Person(address)
        path_before = user_path()
        refusals(person)
        installation(person)
        session(person)
        update(person, second)
        removal(person, path_before)
    finally:
        server.terminate()
        server.wait()
        shutil.rmtree(WORK, ignore_errors=True)
    raise SystemExit(failed)


if __name__ == "__main__":
    main()
