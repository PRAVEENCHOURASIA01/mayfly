import json
import socket
import sys
import time

SCRIPT = """
return {
  inner: `${window.innerWidth}x${window.innerHeight}`,
  screen: `${screen.width}x${screen.height}`,
  zone: Intl.DateTimeFormat().resolvedOptions().timeZone,
  offset: new Date().getTimezoneOffset(),
  languages: navigator.languages.join(","),
  agent: navigator.userAgent,
  cores: navigator.hardwareConcurrency,
};
"""

FONTS = """
const span = document.createElement("span");
span.textContent = "mmmmmmmmmmlliWQ@0123456789";
span.style.cssText = "position:absolute;font-size:72px;white-space:nowrap";
document.body.append(span);
const width = (family) => {
  span.style.fontFamily = family;
  return span.getBoundingClientRect().width;
};
const seen = [];
for (const fallback of ["serif", "sans-serif", "monospace"]) {
  for (const family of ["B612", "B612 Mono", "DejaVu Sans", "DejaVu Sans Mono"]) {
    if (width(`"${family}", ${fallback}`) !== width(fallback)) seen.push(family);
  }
}
const control = width("serif") !== width("monospace");
span.remove();
return [control, [...new Set(seen)]];
"""


class Browser:
    def __init__(self, limit):
        deadline = time.monotonic() + limit
        while True:
            try:
                self.link = socket.create_connection(("127.0.0.1", 2828), 2)
                break
            except OSError:
                if time.monotonic() > deadline:
                    raise SystemExit("KIT browser never answered") from None
                time.sleep(0.2)
        self.link.settimeout(90)
        self.buffer = b""
        self.count = 0
        self.read()

    def read(self):
        while b":" not in self.buffer:
            self.buffer += self.link.recv(65536)
        length, _, rest = self.buffer.partition(b":")
        while len(rest) < int(length):
            rest += self.link.recv(65536)
        self.buffer = rest[int(length):]
        return json.loads(rest[: int(length)])

    def ask(self, name, **parameters):
        self.count += 1
        message = json.dumps([0, self.count, name, parameters]).encode()
        self.link.sendall(b"%d:%s" % (len(message), message))
        _, _, error, result = self.read()
        if error:
            raise RuntimeError(f"{name}: {error['message']}")
        return result.get("value", result) if isinstance(result, dict) else result


def visit(browser, page):
    for _ in range(3):
        try:
            browser.ask("WebDriver:Navigate", url=page)
            text = browser.ask("WebDriver:ExecuteScript", script="return document.body.innerText", args=[])
            print("KIT page", " ".join(text.split())[:300])
            return
        except RuntimeError as problem:
            print("KIT retry", " ".join(str(problem).split())[:160])


def sizes(browser, seconds):
    seen = []
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        size = browser.ask("WebDriver:ExecuteScript", script=SCRIPT, args=[])["inner"]
        if seen[-1:] != [size]:
            seen.append(size)
        time.sleep(0.05)
    return seen


def main():
    browser = Browser(60)
    browser.ask("WebDriver:NewSession")
    browser.ask("WebDriver:SetTimeouts", pageLoad=80000, script=30000)
    visit(browser, sys.argv[1])
    if sys.argv[2:] == ["size"]:
        print("KIT size", ">".join(sizes(browser, 2)))
        return
    time.sleep(1)
    facts = browser.ask("WebDriver:ExecuteScript", script=SCRIPT, args=[])
    print("KIT identity", json.dumps(facts, sort_keys=True))
    measures, fonts = browser.ask("WebDriver:ExecuteScript", script=FONTS, args=[])
    print("KIT fonts", ("hidden" if not fonts else "seen " + ", ".join(fonts)) if measures else "not measured")
    width, height = map(int, facts["inner"].split("x"))
    print("KIT rounded", "yes" if width % 200 == 0 and height % 100 == 0 else "no", facts["inner"])


main()
