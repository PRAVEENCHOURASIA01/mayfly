import { readdir, readFile } from "node:fs/promises";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const DIST = fileURLToPath(new URL("../dist/", import.meta.url));
const BASE = "/mayfly/";
const OWN = "https://praveenchourasia01.github.io/mayfly/";
const PHRASES = ["Not independently audited.", "Tor is a trademark of The Tor Project", "not endorsed or sponsored by, or affiliated with, the Tor Project"];
const FORBIDDEN = [/\buntraceable\b/i, /\bunhackable\b/i, /\bmilitary[- ]grade\b/i, /\b100% (?:secure|anonymous|private)\b/i];

const files = (await readdir(DIST, { recursive: true, withFileTypes: true }))
  .filter((entry) => entry.isFile())
  .map((entry) => join(entry.parentPath, entry.name).slice(DIST.length));
const known = new Set(files);
const pages = new Map();
for (const file of files.filter((name) => name.endsWith(".html"))) {
  pages.set(file, await readFile(join(DIST, file), "utf8"));
}
const problems = [];
const wrong = (file, text) => problems.push(`${file}: ${text}`);
const inside = (address) => {
  const path = decodeURIComponent(address.slice(BASE.length).split("#")[0]);
  return path === "" || path.endsWith("/") ? `${path}index.html` : path;
};
let links = 0;

for (const [file, html] of pages) {
  const text = html.replace(/<[^>]+>/g, " ").replace(/\s+/g, " ");
  for (const phrase of PHRASES) {
    if (!text.includes(phrase)) wrong(file, `does not say "${phrase}"`);
  }
  for (const sentence of text.split(/(?<=[.?!])\s/)) {
    if (FORBIDDEN.some((pattern) => pattern.test(sentence)) && !/\b(?:not|never|no|nor|none|nobody)\b/i.test(sentence)) {
      wrong(file, `claims too much: ${sentence.trim()}`);
    }
  }
  const policy = html.match(/<meta http-equiv="Content-Security-Policy" content="([^"]*)"/)?.[1] ?? "";
  if (!policy.includes("default-src 'none'") || /unsafe|https?:|\*|data:/.test(policy)) wrong(file, `has a weak policy: ${policy}`);
  if (/\sstyle="/.test(html) || /<style/.test(html)) wrong(file, "has an inline style, which the policy blocks");
  if (/<script(?![^>]*\ssrc=)/.test(html) || /\son[a-z]+="/.test(html)) wrong(file, "has an inline script, which the policy blocks");
  if ((html.match(/<h1[\s>]/g) ?? []).length !== 1) wrong(file, "needs exactly one main heading");
  for (const [tag, name, address] of [...html.matchAll(/<[^>]*?\s(href|src|poster)="([^"]*)"[^>]*>/g)]) {
    links += 1;
    const loads = name !== "href" || (tag.startsWith("<link") && !tag.includes('rel="canonical"'));
    if (address.startsWith("#")) {
      if (!html.includes(`id="${address.slice(1)}"`)) wrong(file, `links to a missing part ${address}`);
    } else if (address.startsWith(BASE)) {
      const goal = inside(address);
      const part = address.split("#")[1];
      if (!known.has(goal)) wrong(file, `links to a missing page ${address}`);
      else if (part && !pages.get(goal)?.includes(`id="${part}"`)) wrong(file, `links to a missing part ${address}`);
    } else if (loads) {
      wrong(file, `loads something from another place: ${address}`);
    } else if (!/^(?:https|mailto):/.test(address)) {
      wrong(file, `has a link that leads nowhere: ${address}`);
    } else if (address.startsWith(OWN) && !known.has(inside(BASE + address.slice(OWN.length)))) {
      wrong(file, `links to a missing page ${address}`);
    }
  }
}
for (const file of files.filter((name) => /\.(?:css|js)$/.test(name))) {
  const text = await readFile(join(DIST, file), "utf8");
  if (/url\(["']?(?:https?:)?\/\/|@import\s+["'(]*https?:/.test(text)) wrong(file, "loads something from another site");
  if (/\bfetch\(|XMLHttpRequest|sendBeacon|WebSocket|localStorage|sessionStorage|document\.cookie/.test(text)) wrong(file, "sends or stores something");
}

for (const problem of problems) console.log(`FAIL  ${problem}`);
if (problems.length === 0) console.log(`PASS  ${pages.size} pages, ${links} links and addresses, no requests to other sites`);
process.exit(problems.length === 0 ? 0 : 1);
