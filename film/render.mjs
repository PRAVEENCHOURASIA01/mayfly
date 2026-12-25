import { spawn } from "node:child_process";
import { once } from "node:events";
import { createReadStream } from "node:fs";
import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { extname, join, normalize } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = fileURLToPath(new URL(".", import.meta.url));
const FONTS = join(HERE, "../site/node_modules/@fontsource/");
const OUT = join(HERE, "../out/film/");
const CHROME = process.env.CHROME ?? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".json": "application/json", ".png": "image/png", ".woff2": "font/woff2" };
const RATE = 60;
const FRAMES = 30 * RATE;

const options = Object.fromEntries(process.argv.slice(2).map((word) => word.replace(/^--/, "").split("=")));
const samples = Number(options.samples ?? 16);
const lanes = Number(options.lanes ?? 3);
const stills = options.stills ? options.stills.split(",").map((second) => Math.min(FRAMES - 1, Math.round(Number(second) * RATE))) : null;
const sinks = new Map();

const server = createServer(async (request, response) => {
  const path = normalize(decodeURIComponent(new URL(request.url, "http://localhost").pathname));
  if (request.method === "POST") {
    const [, lane] = path.split("/");
    const sink = sinks.get(lane);
    for await (const piece of request) if (!sink.write(piece)) await once(sink, "drain");
    response.end();
    return;
  }
  const file = path.startsWith("/fonts/") ? join(FONTS, path.slice(7)) : join(HERE, path);
  response.setHeader("content-type", TYPES[extname(file)] ?? "application/octet-stream");
  createReadStream(file).on("error", () => response.writeHead(404).end()).pipe(response);
});
server.listen(0, "127.0.0.1");
await once(server, "listening");
const address = `http://127.0.0.1:${server.address().port}`;

const profile = await mkdtemp(join(tmpdir(), "mayfly-film-"));
const chrome = spawn(CHROME, ["--headless=new", "--remote-debugging-port=0", `--user-data-dir=${profile}`, "--use-angle=metal", "--no-first-run", "--disable-background-timer-throttling", "--disable-renderer-backgrounding", "about:blank"], { stdio: ["ignore", "ignore", "pipe"] });
const port = await new Promise((found, failed) => {
  let text = "";
  chrome.stderr.on("data", (piece) => {
    text += piece;
    const match = text.match(/ws:\/\/127\.0\.0\.1:(\d+)/);
    if (match) found(match[1]);
  });
  chrome.once("exit", () => failed(new Error(`Chrome stopped: ${text}`)));
});

async function page() {
  const tab = await (await fetch(`http://127.0.0.1:${port}/json/new?${address}/film.html`, { method: "PUT" })).json();
  const socket = new WebSocket(tab.webSocketDebuggerUrl);
  await once(socket, "open");
  let last = 0;
  const waiting = new Map();
  socket.addEventListener("message", ({ data }) => {
    const { id, result, error } = JSON.parse(data);
    if (!waiting.has(id)) return;
    const [done, failed] = waiting.get(id);
    waiting.delete(id);
    if (error || result.exceptionDetails) failed(new Error(error?.message ?? result.exceptionDetails.exception?.description));
    else done(result.result.value);
  });
  const run = (expression) =>
    new Promise((done, failed) => {
      last += 1;
      waiting.set(last, [done, failed]);
      socket.send(JSON.stringify({ id: last, method: "Runtime.evaluate", params: { expression, awaitPromise: true, returnByValue: true } }));
    });
  for (let tries = 0; !(await run("typeof window.ready === 'object'")); tries += 1) {
    if (tries > 200) throw new Error("the page never loaded");
    await new Promise((done) => setTimeout(done, 50));
  }
  await run("window.ready.then(() => true)");
  return run;
}

function encoder(output, from) {
  const child = spawn("ffmpeg", ["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", "1920x1080", "-r", String(RATE), "-i", "-", "-vf", "vflip", ...output(from)], { stdio: ["pipe", "inherit", "inherit"] });
  return child;
}

async function lane(name, from, to, output) {
  const child = encoder(output, from);
  sinks.set(name, child.stdin);
  const run = await page();
  await run(`deliver(${from}, ${to}, ${samples}, "${address}/${name}").then(() => true)`);
  child.stdin.end();
  const [code] = await once(child, "exit");
  if (code !== 0) throw new Error(`ffmpeg stopped with ${code}`);
}

try {
  await mkdir(OUT, { recursive: true });
  if (stills) {
    const split = Array.from({ length: lanes }, (_, i) => stills.filter((_still, at) => at % lanes === i));
    await Promise.all(split.map(async (mine, i) => {
      for (const frame of mine) await lane(`still-${i}`, frame, frame + 1, () => ["-frames:v", "1", join(OUT, `still-${String(frame).padStart(4, "0")}.png`)]);
    }));
  } else {
    const parts = lanes * 3;
    const jobs = Array.from({ length: parts }, (_, i) => [i, Math.round((FRAMES * i) / parts), Math.round((FRAMES * (i + 1)) / parts)]);
    const queue = [...jobs];
    const work = async () => {
      for (let job = queue.shift(); job; job = queue.shift()) {
        const [i, from, to] = job;
        await lane(`part-${i}`, from, to, () => ["-c:v", "libx264rgb", "-preset", "ultrafast", "-qp", "0", "-pix_fmt", "rgb24", join(OUT, `part-${i}.mkv`)]);
      }
    };
    await Promise.all(Array.from({ length: lanes }, work));
    await writeFile(join(OUT, "parts.txt"), jobs.map(([i]) => `file 'part-${i}.mkv'\n`).join(""));
  }
} finally {
  chrome.kill();
  await once(chrome, "exit").catch(() => {});
  server.close();
  await rm(profile, { recursive: true, force: true, maxRetries: 5 });
}
