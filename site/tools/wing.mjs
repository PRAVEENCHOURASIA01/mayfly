import { readFile, writeFile, mkdir } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const root = new URL("../../", import.meta.url);
const drawing = await readFile(new URL("images/desktop/tree/usr/share/mayfly/wing.svg", root), "utf8");
const lines = drawing
  .replace(/<rect[^>]*\/>/, "")
  .replace(/<path[^>]*fill="#1e1829"\/>/, "")
  .replace(/<circle[^>]*\/>/, "")
  .replaceAll("#4a3f5e", "#000000")
  .replace(/width="1440" height="900" viewBox="[^"]*"/, 'width="2060" height="1100" viewBox="225 142 1030 550"');
const folder = new URL("../src/assets/", import.meta.url);
await mkdir(folder, { recursive: true });
const picture = await sharp(Buffer.from(lines)).png({ compressionLevel: 9, palette: true }).toBuffer();
await writeFile(fileURLToPath(new URL("wing.png", folder)), picture);

const small = lines
  .replaceAll("#000000", "#ffb454")
  .replace(/stroke-width="[^"]*"/g, 'stroke-width="26"')
  .replace(/<g stroke-width="26">\s*(<path[^>]*L[^>]*\/>\s*)+<\/g>/, "")
  .replace(/width="2060" height="1100" viewBox="[^"]*"/, 'width="96" height="96" viewBox="190 -110 1050 1050"');
const mark = await sharp({ create: { width: 96, height: 96, channels: 4, background: "#14101c" } })
  .composite([{ input: Buffer.from(small) }])
  .png({ compressionLevel: 9, palette: true })
  .toBuffer();
await mkdir(new URL("../public/", import.meta.url), { recursive: true });
await writeFile(fileURLToPath(new URL("../public/icon.png", import.meta.url)), mark);
