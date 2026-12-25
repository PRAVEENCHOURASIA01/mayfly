import { Stage } from "./stage.js";
import { Console, INK, Letters, WINDOWS, WING, desktop, wing } from "./props.js";
import cues from "./cues.json" with { type: "json" };
import { add, clamp, frame, inCubic, mix, outCubic, outExpo, part, scale, smooth } from "./maths.js";

const FLAT = [[1, 0, 0], [0, 1, 0], [0, 0, 1]];
const SCREEN = { width: 3.2, height: 2, middle: [0, 1.07, 0] };
const TERMINAL = { width: 3.3, height: (3.3 * Console.size[1]) / Console.size[0], middle: [0, 1.04, 0] };

let stage;
let letters;
let pictures;
let vein;
let session;

const tone = (ink, alpha) => [ink[0], ink[1], ink[2], alpha];
const board = (middle, width, height, [x, y, z] = FLAT) => frame(scale(x, width), scale(y, height), z, middle);
const turned = (angle) => [[Math.cos(angle), 0, -Math.sin(angle)], [0, 1, 0], [Math.sin(angle), 0, Math.cos(angle)]];
const ball = (at, size, ink, more = {}) => ({ kind: "dot", ball: { at, size }, tint: ink, core: 0.5, ...more });
const lamp = (at, size, power = 1) => ball(at, size * 6, tone(INK.lamp, clamp(power)), { core: 1 / 6, gain: 1.5 * power, halo: 0.3 * power });

function phrase(text, t, { at, size, from, until = 99, ink = INK.text, stagger = 0.075, align = 0.5, mono = false, weight = 700, gain = 1, axes = FLAT, pixels, rise = 0.32, tracking = 0, marks = {}, kind = {} }) {
  const words = text.split(" ");
  const space = letters.measure(" ", { mono, weight });
  const made = words.map((word) => letters.word(word, { mono, weight, pixels }));
  const total = made.reduce((sum, word) => sum + word.advance, 0) + space * (words.length - 1);
  let pen = -total * align;
  return made.map((word, i) => {
    const seen = part(t, from + i * stagger, from + i * stagger + 0.75);
    const come = outExpo(seen);
    const go = inCubic(part(t, until - 0.28, until));
    const across = (pen + word.width / 2 - word.pad) * size * (1 + tracking * (t - from));
    pen += word.advance + space;
    const high = (word.height / 2 - word.base) * size - (1 - come) * size * rise + go * size * 0.18;
    const middle = add(at, add(scale(axes[0], across), scale(axes[1], high)));
    return {
      kind: "picture", picture: word.picture, stencil: 1, gain, tint: tone(marks[words[i]] ?? ink, clamp(seen * 4) * (1 - go)), blur: ((1 - come) * 34 + go * 26) * ((pixels ?? 256) / 256),
      model: board(middle, word.width * size, word.height * size, axes), ...kind,
    };
  }).filter((item) => item.tint[3] > 0.002);
}

const fine = (text, t, options) => phrase(text, t, { size: 0.026, weight: 400, pixels: 64, stagger: 0, rise: 0, ink: INK.muted, ...options });

function insect(progress, { middle, width, alpha = 1, skin = 0.5, near = INK.lamp, far = [0.16, 0.09, 0.2], leave = 0, axes = FLAT, tall = width * (2200 / 4120) }) {
  const model = board(middle, width, tall, axes);
  return [
    { kind: "wing", picture: vein.skin, model, near: INK.panel, far: INK.panel, progress, alpha: alpha * skin, leave },
    { kind: "wing", picture: vein.strokes, model, near, far, progress, alpha, leave },
  ];
}

function root(middle, width) {
  const tall = width * (2200 / 4120);
  return add(middle, [((40 + 0.02 * 4040) / 4120 - 0.5) * width, (0.5 - (30 + 0.74 * 2140) / 2200) * tall, 0.002]);
}

function lampScene(t) {
  const middle = [0.25, 1.14, 0];
  const width = 4.6;
  const light = root(middle, width);
  const born = part(t, 0.5, 0.62);
  const flicker = born * (1 - 0.35 * Math.exp(-(t - 0.5) * 5) * Math.sin((t - 0.5) * 46)) ;
  const pull = smooth(part(t, 2.35, 4.5));
  const near = { eye: [light[0] + 0.98, 0.42, 3.9 - t * 0.12], target: [light[0] + 0.98, 0.33, 0] };
  const wide = { eye: [-0.9 + t * 0.14, 0.62, 8.6 - t * 0.14], target: [0.1, 0.72, 0] };
  const grown = outCubic(part(t, 2.4, 4.45)) * 0.999 + part(t, 4.45, 4.5) * 0.001;
  const dim = mix(1, 0.3, smooth(part(t, 3.9, 4.5)));
  return {
    time: t, dusk: 0.3 + pull * 0.7, fov: 28, aperture: mix(0.012, 0.03, pull),
    eye: mix(near.eye, wide.eye, pull), target: mix(near.target, wide.target, pull),
    ring: [light[0], light[2], (t - 0.5) * 1.1, t > 0.5 ? Math.exp(-(t - 0.5) * 0.9) : 0],
    light: 1 - inCubic(part(t, 5.8, 6)),
    items: [
      ...insect(grown, { middle, width, alpha: dim }),
      ...(born > 0 ? [lamp(light, 0.052, flicker * mix(1, 1.1, pull))] : []),
      ...phrase("A mayfly lives", t, { at: [light[0] + 0.24, light[1] + 0.045, 0.01], size: 0.24, from: 0.95, until: 2.7, align: 0 }),
      ...phrase("for one evening.", t, { at: [light[0] + 0.24, light[1] - 0.235, 0.01], size: 0.24, from: 1.3, until: 2.75, align: 0 }),
      ...phrase("So does this desktop.", t, { at: [0.25, 0.92, 0.6], size: 0.43, from: 4.2, until: 6.2, tracking: 0.004 }),
    ],
  };
}

function typing(t, text) {
  const size = 0.62;
  const cell = 0.65 * size;
  const { presses, enter } = cues[text];
  const began = presses[0];
  const done = presses.filter((press) => press <= t).length;
  const pen = presses.reduce((sum, press) => sum + outExpo(part(t, press, press + 0.16)), 0);
  const axes = turned(-0.0);
  const start = -((presses.length + 2) * cell) / 2;
  const cursor = start + (2 + pen) * cell;
  const items = [];
  const put = (letter, i, ink, seen) => {
    const word = letters.word(letter, { mono: true, weight: 700 });
    items.push({
      kind: "picture", picture: word.picture, stencil: 1, tint: tone(ink, clamp(seen * 5)), blur: (1 - outExpo(seen)) * 14, gain: 1 + 0.8 * (1 - outExpo(seen)),
      model: board([start + i * cell + word.width * size * 0.5 - word.pad * size, (word.height / 2 - word.base) * size, 0], word.width * size, word.height * size, axes),
    });
  };
  put("$", 0, INK.muted, 1);
  [...text].forEach((letter, i) => {
    if (i < done && letter !== " ") put(letter, i + 2, INK.text, part(t, presses[i], presses[i] + 0.22));
  });
  const hit = part(t, enter, enter + 0.09) * (1 - part(t, enter + 0.09, enter + 0.4));
  items.push({ kind: "line", from: [cursor + 0.04, 0.2, 0], to: [cursor + cell * 0.92, 0.2, 0], width: 0.66 * (1 + hit * 0.2), tint: tone(INK.lamp, 1), gain: 1.1 + hit * 1.6 });
  const span = presses[presses.length - 1] - began;
  const track = smooth(part(t, began - 0.2, began + span + 0.45));
  const x = mix(start + cell * 2.2, start + cell * (presses.length - 0.6), track);
  return {
    time: t, wet: false, dusk: 0, fov: 26, aperture: 0.09,
    eye: [x + mix(1.25, -0.9, track), 0.42, mix(3.0, 3.9, track)], target: [x, 0.2, 0], roll: mix(-0.03, 0.02, track), items,
  };
}

function consolePlace(column, row) {
  const [u, v] = Console.spot(column, row);
  return add(TERMINAL.middle, [(u - 0.5) * TERMINAL.width, (0.5 - v) * TERMINAL.height, 0]);
}

const FULL_WING = 13.03;

function startScene(t) {
  const run = part(t, 8, 11.4);
  const at = mix(0.9, FULL_WING, run ** 0.92);
  const picture = session.at(at);
  const aim = consolePlace(19.7, 7.2);
  const push = smooth(part(t, 10.25, 12.05));
  const swing = outCubic(part(t, 8, 11));
  const eye = mix([mix(3.1, 0.5, swing), mix(0.3, 0.72, swing), mix(4.6, 6.5, swing)], [aim[0], aim[1], 2.62], push);
  const target = mix([mix(0.35, 0, swing), mix(0.62, 0.72, swing), 0], aim, push);
  const lit = outExpo(part(t, 8, 8.7));
  return {
    time: t, fov: 28, aperture: mix(0.05, 0.004, push), eye, target, light: mix(0.3, 1, lit),
    items: [{ kind: "picture", picture, model: board(TERMINAL.middle, TERMINAL.width, TERMINAL.height), gain: 1.15, tint: [1, 1, 1, 1] }],
    over: fine("A real session, sped up.", t, { ink: INK.text, at: [0, -0.452, 0], from: 8.4, until: 10.8 }),
  };
}

function spot(x, y, z = 0) {
  return add(SCREEN.middle, [(x / 2880 - 0.5) * SCREEN.width, (0.5 - y / 1800) * SCREEN.height, z]);
}

function panel(picture, more = {}) {
  return { kind: "picture", picture, model: board(SCREEN.middle, SCREEN.width, SCREEN.height), gain: 1.15, ...more };
}

function rim(alpha = 1) {
  const [w, h] = [SCREEN.width / 2, SCREEN.height / 2];
  const corners = [[-w, h], [w, h], [w, -h], [-w, -h]].map(([x, y]) => add(SCREEN.middle, [x, y, 0.001]));
  return corners.map((from, i) => ({ kind: "line", from, to: corners[(i + 1) % 4], width: 0.008, tint: tone(INK.line, alpha), gain: 1.4 }));
}

function flying(name, t, lands, away) {
  const picture = pictures.windows[name];
  const come = outExpo(part(t, lands - 0.12, lands + 0.75));
  if (t < lands - 0.12) return [];
  const { x, y } = WINDOWS[name];
  const home = spot(x + picture.width / 2, y + picture.height / 2, 0.004);
  const middle = add(home, scale(away.from, 1 - come));
  const float = 0.0;
  return [{
    kind: "picture", picture, gain: 1.15, tint: [1, 1, 1, clamp(part(t, lands - 0.12, lands + 0.02))], blur: (1 - come) * 14,
    model: board(add(middle, [0, 0, float]), (picture.width / 2880) * SCREEN.width, (picture.height / 1800) * SCREEN.height, turned(away.turn * (1 - come))),
  }];
}

function desktopScene(t) {
  const start = spot(1454, 830);
  const back = outExpo(part(t, 12, 13.6) ** 1.55);
  const orbit = part(t, 12, 16.2);
  const eye = mix([start[0], start[1], 4.06], [mix(-1.7, 1.5, smooth(orbit)), 0.75, 7.5 - orbit * 0.6], back);
  const target = mix(start, [0, 1.14, 0], back);
  const head = (text, from, until) => phrase(text, t, { at: [0, 2.3, 0], size: 0.4, from, until });
  return {
    time: t, fov: 28, aperture: mix(0.004, 0.05, back), eye, target, light: 1 + 0.5 * Math.exp(-(t - 12) * 9),
    ring: [0, 0.2, (t - 12) * 1.6, Math.exp(-(t - 12) * 1.1) * 0.8],
    items: [
      panel(t < 12.5 ? pictures.empty : pictures.ready), ...rim(back),
      ...insect(1, { middle: spot(1440, 840, 0.002), width: (1019.8 / 1440) * SCREEN.width, tall: (616.8 / 900) * SCREEN.height, skin: 0, far: INK.lamp, alpha: 1 - smooth(part(t, 12.05, 13)) }),
      ...flying("files", t, 12.5, { from: [-1.5, 0.35, 1.9], turn: 0.7 }),
      ...flying("editor", t, 13, { from: [1.6, 0.25, 1.9], turn: -0.7 }),
      ...flying("terminal", t, 13.5, { from: [0.2, -0.5, 2.2], turn: 0.25 }),
      ...head("A whole desktop.", 12.75, 14.25), ...head("New every time.", 14.25, 16.3),
    ],
  };
}

const NODES = { desktop: [-2.1, 0.62, 0.5], gateway: [-0.1, 0.5, -0.2], relays: [[1.75, 0.5, -1.3], [3.5, 0.5, -3.6], [6.2, 0.5, -7]], away: [19, 0.5, -24] };

function machine(at, width, title, seen, picture) {
  const height = width * 0.625;
  const come = outExpo(seen);
  const middle = add(at, [0, (1 - come) * -0.2, 0]);
  const axes = turned(0.22);
  const point = (x, y) => add(middle, add(scale(axes[0], x * width), [0, y * height, 0]));
  const corners = [point(-0.5, 0.5), point(0.5, 0.5), point(0.5, -0.5), point(-0.5, -0.5)];
  const alpha = clamp(seen * 3);
  return [
    picture ? { kind: "picture", picture, model: board(middle, width, height, axes), gain: 1.1, tint: [1, 1, 1, alpha] }
      : { kind: "line", from: point(-0.5, 0), to: point(0.5, 0), width: height, tint: tone(INK.panel, alpha) },
    ...corners.map((from, i) => ({ kind: "line", from, to: corners[(i + 1) % 4], width: 0.011, tint: tone(title === "gateway" ? INK.lamp : INK.line, alpha), gain: 1.3 })),
    ...phrase(title, 1, { at: point(0, picture ? 0.62 : -0.07), size: picture ? 0.135 : 0.15, from: 0, mono: true, axes, ink: title === "gateway" ? INK.lamp : INK.muted, kind: {} }).map((item) => ({ ...item, tint: tone(item.tint, alpha), blur: 0 })),
  ];
}

function wayScene(t) {
  const { desktop: here, gateway, relays, away } = NODES;
  const path = [here, gateway, ...relays, away];
  const starts = [16.25, 16.5, 16.75, 16.9, 17.05];
  const items = [];
  path.slice(1).forEach((to, i) => {
    const from = path[i];
    const grown = outCubic(part(t, starts[i], starts[i] + 0.35));
    if (grown > 0) items.push({ kind: "line", from, to: mix(from, to, grown), width: 0.014, tint: tone(INK.lamp, i === 4 ? 0.8 : 0.9), gain: 1.1, ends: [0, i === 4 ? 0.6 : 0] });
  });
  cues.shut.forEach((when, i) => {
    const seen = part(t, when, when + 0.16);
    if (seen <= 0) return;
    const angle = i < 5 ? 0.35 + i * 0.17 : 2.15 + (i - 5) * 0.235;
    const aim = [Math.cos(angle) * 0.8, Math.sin(angle) * 0.62, Math.sin(i * 2.4) * 0.5];
    const from = add(here, scale(aim, 0.72));
    const far = add(here, scale(aim, 1.32 + 0.16 * Math.sin(i * 5.1)));
    if (far[1] < 0.06) far[1] = 0.06;
    if (from[1] < 0.06) from[1] = 0.06;
    const reach = mix(from, far, outExpo(seen));
    const settle = part(t, when + 0.1, when + 0.5);
    items.push({ kind: "line", from, to: reach, width: 0.009, tint: tone(mix(INK.text, INK.muted, settle), mix(1, 0.4, settle)), ends: [0.4, 0] });
    if (seen >= 0.6) items.push(ball(reach, 0.05, tone(mix(INK.text, INK.muted, settle), mix(1, 0.75, settle)), { core: 0.6, gain: 1.2 }));
  });
  relays.forEach((at, i) => {
    const seen = part(t, starts[i + 1] + 0.3, starts[i + 1] + 0.42);
    if (seen > 0) items.push(lamp(at, 0.075 + i * 0.03, seen));
  });
  if (t > 17.2) {
    const long = path.slice(1).map((to, i) => Math.hypot(...to.map((v, axis) => v - path[i][axis])));
    const total = long.reduce((sum, v) => sum + v, 0);
    for (let k = 0; k < 9; k += 1) {
      let far = (((t - 17.2) * 0.42 + k / 9) % 1) ** 1.5 * total;
      let leg = 0;
      while (leg < long.length - 1 && far > long[leg]) far -= long[leg++];
      const at = mix(path[leg], path[leg + 1], clamp(far / long[leg]));
      items.push(ball(at, 0.055 + leg * 0.012, tone(INK.text, part(t, 17.2, 17.5)), { core: 0.55, gain: 1.8 }));
    }
  }
  items.push(...machine(here, 1.3, "desktop", part(t, 16, 16.6), pictures.full), ...machine(gateway, 0.95, "gateway", part(t, 16.2, 16.8), null));
  items.push(...phrase("the Tor network", t, { at: [3.75, 1.02, -3.6], size: 0.27, from: 17.25, until: 18.9, mono: true, ink: INK.lamp, axes: turned(0.1) }));
  const move = outCubic(part(t, 16, 18.8));
  const orbit = part(t, 16, 18.8);
  return {
    time: t, fov: 30, aperture: 0.035, eye: [mix(-3.4, -1.2, move), mix(0.5, 1.15, move), 7.4 + orbit * 0.6], target: [mix(-1.6, 0.05, move), 0.72, 0],
    light: 1 + 0.35 * Math.exp(-(t - 16) * 9),
    items: [...items, ...phrase("One way out.", t, { at: [0.5, 1.62, -0.4], size: 0.5, from: 16.5, until: 18.9 })],
    over: fine("22 other ways out are tried before every session. All must be shut.", t, { ink: INK.text, at: [0, -0.452, 0], from: 17, until: 18.74 }),
  };
}

function closeUp(t, from, to, picture, size, a, b, wide) {
  const run = part(t, from, to);
  const [width, height] = size;
  const place = ([u, v]) => [(u - 0.5) * width, (0.5 - v) * height, 0];
  const target = mix(place(a), place(b), run);
  return {
    time: t, wet: false, dusk: 0, fov: 26, aperture: 0.05 * wide, target, eye: add(target, [mix(0.34, 0.2, run) * wide, -0.12 * wide, wide * mix(2.2, 2.0, run)]), roll: 0.0,
    items: [{ kind: "picture", picture, model: board([0, 0, 0], width, height), gain: 1.25 }],
  };
}

function sealedScene(t) {
  const picture = session.picture(session.frames.length - 1);
  return closeUp(t, 18.75, 19.375, picture, [TERMINAL.width, TERMINAL.height], Console.spot(52, 2.6), Console.spot(66, 2.6), 0.42);
}

function proofScene(t) {
  const picture = pictures.windows.terminal;
  return closeUp(t, 19.375, 20, picture, [picture.width / 700, picture.height / 700], [0.09, 0.225], [0.17, 0.225], 0.3);
}

const CUTS = [
  { from: 20, word: "Files.", name: "files", a: [0.42, 0.34], b: [0.55, 0.38], wide: 0.62 },
  { from: 20.5, word: "Notes.", name: "editor", a: [0.2, 0.2], b: [0.28, 0.26], wide: 0.52 },
  { from: 21, word: "History.", name: "terminal", a: [0.55, 0.2], b: [0.42, 0.2], wide: 0.46 },
];

function neverScene(t) {
  if (t >= 21.5) {
    return {
      time: t, wet: false, dusk: 0, fov: 28, aperture: 0, eye: [0, 0, 6 - (t - 21.5) * 0.22], target: [0, 0, 0],
      items: phrase("Never saved.", t, { at: [0, -0.16, 0], size: 0.62, from: 21.44, stagger: 0.1, until: 22.12 }),
    };
  }
  const cut = CUTS.findLast(({ from }) => t >= from);
  const picture = pictures.windows[cut.name];
  const shot = closeUp(t, cut.from, cut.from + 0.5, picture, [picture.width / 700, picture.height / 700], cut.a, cut.b, cut.wide);
  shot.items[0].gain = 0.34;
  shot.items[0].blur = 3;
  shot.over = phrase(cut.word, t, { at: [0, -0.06, 0], size: 0.2, from: cut.from - 0.1, rise: 0.14 });
  return shot;
}

function burnScene(t) {
  const burn = part(t, cues.burn, cues.burn + 2.5);
  const rise = smooth(part(t, 23.5, 26.6));
  const items = burn <= 0 ? [panel(pictures.full), ...rim()] : [{ kind: "shards", picture: pictures.full, model: board(SCREEN.middle, SCREEN.width, SCREEN.height), grid: [320, 200], burn: burn * 1.86, time: t, hot: INK.lamp, cold: INK.line }];
  if (burn > 0) items.push(...rim(1 - part(t, cues.burn, cues.burn + 0.3)));
  return {
    time: t, fov: 28, aperture: 0.03, eye: [mix(-0.5, 0.2, rise), mix(0.6, 0.9, rise), mix(7.0, 6.3, rise)], target: [0, mix(0.72, 1.0, rise), 0],
    light: 1 - smooth(part(t, 26.0, 26.5)),
    items: [...items, ...phrase("Gone in 38 milliseconds.", t, { at: [0, 0.92, 0.3], size: 0.34, from: 24.75, until: 26.35 })],
    over: fine("Time to stop both machines, measured on a MacBook. The rest is for show.", t, { at: [0, -0.452, 0], from: 24.9, until: 26.3 }),
  };
}

function lastScene(t) {
  const light = [0, 1.02, 0];
  const born = part(t, 26.5, 26.62);
  const out = part(t, 29.5, 29.56);
  const power = born * (1 - out) * (1 - 0.35 * Math.exp(-(t - 26.5) * 5) * Math.sin((t - 26.5) * 46));
  const size = 0.62;
  const width = letters.measure("mayfly", { mono: true });
  const at = [0.09, 0.62, 0];
  const fade = 1 - part(t, 29.05, 29.45);
  const word = phrase("mayfly", t, { at, size, from: 26.62, mono: true, ink: INK.lamp, rise: 0.1, kind: { dry: true } });
  return {
    time: t, fov: 28, aperture: 0.02, eye: [0, 0.5, 6.4 - (t - 26.5) * 0.09], target: [0, 0.28, 0], dusk: 0.8 * part(t, 26.5, 27.5) * (1 - part(t, 29.4, 29.9)),
    ring: [light[0], 0, (t - 26.5) * 1.1, Math.exp(-Math.max(0, t - 26.5) * 0.9)],
    light: 1 - part(t, 29.7, 29.95),
    items: [
      ...word.map((item) => ({ ...item, tint: tone(item.tint, item.tint[3] * fade) })),
      lamp(add(at, [(-width / 2) * size - 0.17, 0.19, 0]), 0.068, power),
      ...phrase("One session. Then it’s gone.", t, { at: [0, 0.26, 0], size: 0.2, from: 27, until: 29.45, stagger: 0.09, kind: { dry: true } }),
    ],
    over: [
      ...fine("Free and open source.  praveenchourasia01.github.io/mayfly", t, { at: [0, -0.20, 0], size: 0.031, from: 27.6, until: 29.45, ink: INK.text }),
      ...fine("Not independently audited. Mayfly does not make anyone untraceable.", t, { at: [0, -0.405, 0], size: 0.0235, from: 27.6, until: 29.45 }),
      ...fine("Tor is a trademark of The Tor Project. This product is not endorsed or sponsored by, or affiliated with, the Tor Project.", t, { at: [0, -0.449, 0], size: 0.0235, from: 27.6, until: 29.45 }),
    ],
  };
}

const SCENES = [
  [0, lampScene], [6, (t) => typing(t, "mayfly up")], [8, startScene], [12, desktopScene], [16, wayScene], [18.75, sealedScene], [19.375, proofScene],
  [20, neverScene], [22, (t) => (t < 22.12 ? neverScene(t) : typing(t, "mayfly burn"))], [23.5, burnScene], [26.5, lastScene],
];

const RATE = 60;

async function prepare() {
  await Promise.all(['400 40px "Film"', '700 40px "Film"', '400 40px "Film Mono"', '700 40px "Film Mono"'].map((font) => document.fonts.load(font)));
  stage = new Stage(document.querySelector("canvas"));
  letters = new Letters(stage);
  vein = wing(stage);
  pictures = await desktop(stage);
  session = new Console(stage, await (await fetch("footage/console.json")).json());
}

function show(number, samples) {
  const middle = (number + 0.5) / RATE;
  const [, scene] = SCENES.findLast(([from]) => middle >= from);
  stage.render((offset) => scene(middle + (offset * 0.55) / RATE), samples, number);
}

async function deliver(from, to, samples, address) {
  for (let number = from; number < to; number += 1) {
    show(number, samples);
    const answer = await fetch(`${address}/${number}`, { method: "POST", body: stage.read() });
    if (!answer.ok) throw new Error(`frame ${number} was refused`);
  }
}

Object.assign(window, { ready: prepare(), deliver });
