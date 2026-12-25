import { linear } from "./stage.js";

export const HEX = { ground: "#14101c", panel: "#1e1829", line: "#4a3f5e", text: "#f1e8dc", muted: "#a499b5", lamp: "#ffb454", wing: "#8fe3d0", alarm: "#ff6b78" };
export const INK = Object.fromEntries(Object.entries(HEX).map(([name, hex]) => [name, linear(hex)]));

const ROOT = [0.02, 0.74];
const EDGE = [
  [ROOT, [0.2, 0.42], [0.58, 0.08], [0.93, 0.05]],
  [[0.93, 0.05], [1.02, 0.12], [0.97, 0.36], [0.84, 0.56]],
  [[0.84, 0.56], [0.7, 0.78], [0.48, 0.95], [0.3, 0.93]],
  [[0.3, 0.93], [0.17, 0.92], [0.08, 0.84], ROOT],
];
const VEINS = [
  [ROOT, [0.24, 0.47], [0.6, 0.17], [0.96, 0.13]],
  [ROOT, [0.26, 0.54], [0.62, 0.29], [0.96, 0.27]],
  [ROOT, [0.27, 0.61], [0.6, 0.44], [0.91, 0.43]],
  [ROOT, [0.26, 0.68], [0.54, 0.59], [0.82, 0.59]],
  [ROOT, [0.23, 0.74], [0.46, 0.74], [0.68, 0.75]],
  [ROOT, [0.19, 0.79], [0.34, 0.84], [0.5, 0.88]],
];
const CROSSINGS = [[0, 0.45], [0, 0.63], [0, 0.81], [1, 0.38], [1, 0.56], [1, 0.74], [1, 0.9], [2, 0.48], [2, 0.67], [2, 0.86], [3, 0.58], [3, 0.8], [4, 0.7]];
const PAD = 40;
const CELL = [24, 46];

export const WING = { width: 1.04, height: 1.04 * (1100 / 2060), root: ROOT };

function sheet(width, height) {
  const canvas = new OffscreenCanvas(width, height);
  return { canvas, ink: canvas.getContext("2d", { willReadFrequently: false }) };
}

function along(curve, t) {
  const r = 1 - t;
  const w = [r ** 3, 3 * r * r * t, 3 * r * t * t, t ** 3];
  return [0, 1].map((axis) => curve.reduce((sum, point, i) => sum + point[axis] * w[i], 0));
}

export function wing(stage) {
  const [width, height] = [4120, 2200];
  const spot = ([x, y]) => [40 + x * (width - 80), 30 + y * (height - 60)];
  const root = spot(ROOT);
  const reach = ([x, y]) => Math.hypot(x - root[0], y - root[1]) / (width * 1.04);
  const strokes = sheet(width, height);
  strokes.ink.lineCap = "round";
  const stroke = (at, thick) => {
    const steps = 160;
    for (let i = 0; i < steps; i += 1) {
      const [a, b] = [spot(at(i / steps)), spot(at((i + 1) / steps))];
      const when = Math.round(255 * reach(a));
      strokes.ink.strokeStyle = `rgb(${when} ${when} ${when})`;
      strokes.ink.lineWidth = thick * (1 - 0.35 * (i / steps));
      strokes.ink.beginPath();
      strokes.ink.moveTo(...a);
      strokes.ink.lineTo(...b);
      strokes.ink.stroke();
    }
  };
  for (const [vein, share] of CROSSINGS) {
    const from = along(VEINS[vein], share);
    let to = along(VEINS[vein + 1], share);
    let best = 1;
    for (let t = 0; t <= 1; t += 0.01) {
      const spotted = along(VEINS[vein + 1], t);
      const far = Math.hypot(spotted[0] - from[0] + 0.012, spotted[1] - from[1]);
      if (far < best) [best, to] = [far, spotted];
    }
    stroke((t) => [from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t], 5);
  }
  for (const vein of VEINS) stroke((t) => along(vein, t), 9);
  for (const curve of EDGE.slice(1)) stroke((t) => along(curve, t), 11);
  stroke((t) => along(EDGE[0], t), 24);
  const skin = sheet(width / 4, height / 4);
  skin.ink.scale(0.25, 0.25);
  skin.ink.beginPath();
  skin.ink.moveTo(...root);
  for (const [, b, c, d] of EDGE) skin.ink.bezierCurveTo(...spot(b), ...spot(c), ...spot(d));
  const fill = skin.ink.createRadialGradient(...root, 0, ...root, width * 1.04);
  fill.addColorStop(0, "rgb(0 0 0)");
  fill.addColorStop(1, "rgb(255 255 255)");
  skin.ink.fillStyle = fill;
  skin.ink.fill();
  return { strokes: stage.texture(strokes.canvas, true), skin: stage.texture(skin.canvas, true) };
}

export class Letters {
  constructor(stage) {
    this.stage = stage;
    this.kept = new Map();
    this.ruler = sheet(8, 8).ink;
  }

  font({ mono, weight = 700 }, size) {
    return `${weight} ${size}px "${mono ? "Film Mono" : "Film"}"`;
  }

  word(text, style) {
    const pixels = style.pixels ?? 256;
    const key = `${text}|${style.mono}|${style.weight}|${pixels}`;
    if (!this.kept.has(key)) {
      this.ruler.font = this.font(style, pixels);
      const advance = this.ruler.measureText(text).width;
      const pad = pixels * 0.35;
      const { canvas, ink } = sheet(Math.ceil(advance + 2 * pad), Math.ceil(pixels * 1.7));
      ink.font = this.font(style, pixels);
      ink.fillStyle = "#fff";
      ink.textBaseline = "alphabetic";
      ink.fillText(text, pad, pixels * 1.2);
      this.kept.set(key, { picture: this.stage.texture(canvas), advance: advance / pixels, width: canvas.width / pixels, height: canvas.height / pixels, pad: pad / pixels, base: 1.7 - 1.2 });
    }
    return this.kept.get(key);
  }

  measure(text, style) {
    this.ruler.font = this.font(style, 256);
    return this.ruler.measureText(text).width / 256;
  }
}

function dots(ink, symbol, x, y) {
  const bits = symbol.codePointAt(0) - 0x2800;
  const order = [[0x01, 0x08], [0x02, 0x10], [0x04, 0x20], [0x40, 0x80]];
  order.forEach((row, down) =>
    row.forEach((bit, across) => {
      if (!(bits & bit)) return;
      ink.beginPath();
      ink.arc(x + CELL[0] * (0.25 + 0.5 * across), y + CELL[1] * (0.125 + 0.25 * down), 4.1, 0, 7);
      ink.fill();
    }),
  );
}

function rule(ink, symbol, x, y) {
  const [w, h] = CELL;
  const [cx, cy] = [Math.round(x + w / 2), Math.round(y + h / 2)];
  const arms = { "─": "lr", "│": "ud", "┌": "rd", "┐": "ld", "└": "ru", "┘": "lu" }[symbol];
  const thick = 2;
  for (const arm of arms) {
    if (arm === "l") ink.fillRect(x, cy - 1, w / 2 + 1, thick);
    if (arm === "r") ink.fillRect(cx - 1, cy - 1, w / 2 + 1, thick);
    if (arm === "u") ink.fillRect(cx - 1, y, thick, h / 2 + 1);
    if (arm === "d") ink.fillRect(cx - 1, cy - 1, thick, h / 2 + 1);
  }
}

function cells(ink, text) {
  let color = HEX.text;
  let ground = null;
  let bold = false;
  text.split("\n").slice(0, 24).forEach((line, row) => {
    let column = 0;
    for (const [piece, code] of line.matchAll(/\x1b\[([0-9;:]*)m|[^\x1b]/gu)) {
      if (code === undefined) {
        if (piece.startsWith("\x1b")) continue;
        const [x, y] = [PAD + column * CELL[0], PAD + row * CELL[1]];
        if (ground && ground !== HEX.ground) {
          ink.fillStyle = ground;
          ink.fillRect(x, y, CELL[0], CELL[1]);
        }
        ink.fillStyle = color;
        const point = piece.codePointAt(0);
        if (point > 0x2800 && point < 0x2900) dots(ink, piece, x, y);
        else if ("─│┌┐└┘".includes(piece)) rule(ink, piece, x, y);
        else if (point >= 0x2581 && point <= 0x2588) {
          const high = (CELL[1] * (point - 0x2580)) / 8;
          ink.fillRect(x, y + CELL[1] - high, CELL[0], high);
        } else if (piece === "●") {
          ink.beginPath();
          ink.arc(x + 12, y + 23, 8, 0, 7);
          ink.fill();
        } else if (piece !== " ") {
          ink.font = `${bold ? 700 : 400} 36.8px "Film Mono"`;
          ink.fillText(piece, x, y + 35);
        }
        column += 1;
        continue;
      }
      const words = (code || "0").split(";").map(Number);
      while (words.length > 0) {
        const word = words.shift();
        if (word === 0) [color, ground, bold] = [HEX.text, null, false];
        if (word === 1) bold = true;
        if (word === 22) bold = false;
        if (word === 39) color = HEX.text;
        if (word === 49) ground = null;
        if (word === 38 || word === 48) {
          words.shift();
          const hex = `#${words.splice(0, 3).map((v) => v.toString(16).padStart(2, "0")).join("")}`;
          if (word === 38) color = hex;
          else ground = hex;
        }
      }
    }
  });
}

export class Console {
  constructor(stage, frames) {
    this.stage = stage;
    this.frames = frames;
    this.kept = new Map();
  }

  static size = [80 * CELL[0] + 2 * PAD, 24 * CELL[1] + 2 * PAD];

  static spot(column, row) {
    return [(PAD + column * CELL[0]) / Console.size[0], (PAD + row * CELL[1]) / Console.size[1]];
  }

  at(seconds) {
    let index = 0;
    while (index + 1 < this.frames.length && this.frames[index + 1][0] <= seconds) index += 1;
    return this.picture(index);
  }

  picture(index) {
    if (!this.kept.has(index)) {
      const { canvas, ink } = sheet(...Console.size);
      ink.fillStyle = HEX.ground;
      ink.fillRect(0, 0, ...Console.size);
      ink.strokeStyle = HEX.line;
      ink.lineWidth = 3;
      ink.strokeRect(1.5, 1.5, Console.size[0] - 3, Console.size[1] - 3);
      cells(ink, this.frames[index][1]);
      this.kept.set(index, this.stage.texture(canvas));
    }
    return this.kept.get(index);
  }
}

export const WINDOWS = {
  files: { x: 190, y: 150 },
  editor: { x: 1410, y: 250 },
  terminal: { x: 800, y: 1070 },
};

export async function desktop(stage) {
  const load = async (name) => createImageBitmap(await (await fetch(`footage/${name}.png`)).blob());
  const [empty, bar, ...windows] = await Promise.all(["desktop", "bar", ...Object.keys(WINDOWS)].map(load));
  const { canvas, ink } = sheet(2880, 1800);
  ink.drawImage(empty, 0, 0);
  const pictures = { empty: stage.texture(empty), windows: {} };
  ink.drawImage(bar, 0, 1730);
  pictures.ready = stage.texture(canvas);
  Object.keys(WINDOWS).forEach((name, i) => {
    pictures.windows[name] = stage.texture(windows[i]);
    ink.drawImage(windows[i], WINDOWS[name].x, WINDOWS[name].y);
  });
  pictures.full = stage.texture(canvas);
  return pictures;
}
