import http.server
import re
import sys
from pathlib import Path
from urllib.parse import unquote

CHUNK = 256 * 1024
CUT_ABOVE = 20 * 1000 * 1000


class Releases(http.server.BaseHTTPRequestHandler):
    folder = Path()
    log = Path()
    cut = set()

    def do_GET(self):
        name = unquote(self.path)
        path = (self.folder / name.lstrip("/")).resolve()
        if not path.is_relative_to(self.folder) or not path.is_file():
            self.record(404, name)
            self.send_error(404)
            return
        size = path.stat().st_size
        wanted = re.fullmatch(r"bytes=(\d+)-", self.headers.get("Range", ""))
        start = int(wanted.group(1)) if wanted else 0
        if wanted and start >= size:
            self.record(416, name)
            self.send_error(416)
            return
        self.record(206 if wanted else 200, f"{name} from {start}")
        self.send_response(206 if wanted else 200)
        self.send_header("Content-Length", str(size - start))
        if wanted:
            self.send_header("Content-Range", f"bytes {start}-{size - 1}/{size}")
        self.end_headers()
        self.send_part(path, start, self.last_byte(name, start, size))

    def last_byte(self, name, start, size):
        if size > CUT_ABOVE and name not in self.cut:
            self.cut.add(name)
            self.record("cut", name)
            return start + (size - start) // 2
        return size

    def send_part(self, path, start, end):
        with path.open("rb") as file:
            file.seek(start)
            while (left := end - file.tell()) > 0:
                try:
                    self.wfile.write(file.read(min(CHUNK, left)))
                except (BrokenPipeError, ConnectionResetError):
                    return
        self.close_connection = True

    def record(self, status, text):
        with self.log.open("a") as log:
            log.write(f"{status} {text}\n")

    def log_message(self, *_):
        return


def main():
    if len(sys.argv) != 4:
        raise SystemExit("usage: release_server.py <folder> <log> <port-file>")
    Releases.folder = Path(sys.argv[1]).resolve()
    Releases.log = Path(sys.argv[2])
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Releases)
    Path(sys.argv[3]).write_text(str(server.server_address[1]))
    server.serve_forever()


if __name__ == "__main__":
    main()
