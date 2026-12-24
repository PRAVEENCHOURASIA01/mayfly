import json
import os
import subprocess
import sys
import tempfile
import threading
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

DIST = Path(__file__).resolve().parent.parent / "dist"
VERSION = "13.9.1"
PAGES = ["", "install/", "limits/", "docs/decisions/"]
CATEGORIES = ["performance", "accessibility", "best-practices", "seo"]
LEAST = 95


class Quiet(SimpleHTTPRequestHandler):
    def log_message(self, *_):
        pass


def serve(folder):
    os.symlink(DIST, Path(folder) / "mayfly")
    server = ThreadingHTTPServer(("127.0.0.1", 0), partial(Quiet, directory=folder))
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return f"http://127.0.0.1:{server.server_port}/mayfly/"


def measure(address):
    command = [
        "npx", "--yes", f"lighthouse@{VERSION}", address, "--quiet", "--output=json", "--output-path=stdout",
        "--chrome-flags=--headless=new", f"--only-categories={','.join(CATEGORIES)}",
    ]
    answer = subprocess.run(command, capture_output=True, text=True)
    if answer.returncode != 0:
        raise SystemExit(f"FAIL  Lighthouse stopped at {address}:\n{answer.stderr[-2000:]}")
    return json.loads(answer.stdout)


def only_the_policy_is_in_the_way(result, name):
    parts = [part["id"] for part in result["categories"][name]["auditRefs"] if part["weight"] > 0]
    faults = [result["audits"][part] for part in parts if (result["audits"][part]["score"] or 0) < 1 and result["audits"][part]["scoreDisplayMode"] != "notApplicable"]
    return [fault["id"] for fault in faults] == ["robots-txt"] and "CSP violation" in faults[0].get("explanation", "")


def main():
    failed = False
    with tempfile.TemporaryDirectory() as folder:
        site = sys.argv[1].rstrip("/") + "/" if len(sys.argv) > 1 else serve(folder)
        warm_up = measure(site)["audits"]["total-blocking-time"]["displayValue"]
        print(f"INFO  the first start of Chrome is not counted: {warm_up} of blocking time", flush=True)
        for page in PAGES:
            result = measure(site + page)
            scores = {name: round(100 * (result["categories"][name]["score"] or 0)) for name in CATEGORIES}
            blocked = [name for name in CATEGORIES if scores[name] < LEAST and only_the_policy_is_in_the_way(result, name)]
            good = all(scores[name] >= LEAST or name in blocked for name in CATEGORIES)
            failed |= not good
            print(f"{'PASS' if good else 'FAIL'}  /{page}: {', '.join(f'{name} {score}' for name, score in scores.items())}", flush=True)
            for name in blocked:
                print(f"      {name}: the only fault is that the site's own policy stops Lighthouse from fetching robots.txt")
            if not good:
                for audit in result["audits"].values():
                    if audit["score"] is not None and audit["score"] < 0.9:
                        print(f"      {audit['id']}: {audit.get('displayValue', '')}")
    raise SystemExit(failed)


if __name__ == "__main__":
    main()
