export const clamp = (x, low = 0, high = 1) => Math.min(high, Math.max(low, x));
export const mix = (a, b, t) => (Array.isArray(a) ? a.map((v, i) => v + (b[i] - v) * t) : a + (b - a) * t);
export const part = (t, from, to) => clamp((t - from) / (to - from));
export const smooth = (x) => x * x * x * (x * (x * 6 - 15) + 10);
export const outExpo = (x) => (x >= 1 ? 1 : (1 - 2 ** (-10 * x)) / (1 - 2 ** -10));
export const outCubic = (x) => 1 - (1 - x) ** 3;
export const inCubic = (x) => x ** 3;

export const add = (a, b) => a.map((v, i) => v + b[i]);
export const sub = (a, b) => a.map((v, i) => v - b[i]);
export const scale = (a, s) => a.map((v) => v * s);
export const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
export const length = (a) => Math.hypot(...a);
export const unit = (a) => scale(a, 1 / (length(a) || 1));

export function times(a, b) {
  const out = new Array(16);
  for (let c = 0; c < 4; c += 1) {
    for (let r = 0; r < 4; r += 1) {
      out[c * 4 + r] = a[r] * b[c * 4] + a[4 + r] * b[c * 4 + 1] + a[8 + r] * b[c * 4 + 2] + a[12 + r] * b[c * 4 + 3];
    }
  }
  return out;
}

export function frame(x, y, z, origin) {
  return [...x, 0, ...y, 0, ...z, 0, ...origin, 1];
}

export function lens(fov, aspect, near, far) {
  const f = 1 / Math.tan((fov * Math.PI) / 360);
  return [f / aspect, 0, 0, 0, 0, f, 0, 0, 0, 0, (far + near) / (near - far), -1, 0, 0, (2 * far * near) / (near - far), 0];
}

export function view(eye, target, roll = 0) {
  const z = unit(sub(eye, target));
  const right = unit(cross([Math.sin(roll), Math.cos(roll), 0], z));
  const up = cross(z, right);
  const dot = (a) => -(a[0] * eye[0] + a[1] * eye[1] + a[2] * eye[2]);
  return {
    matrix: [right[0], up[0], z[0], 0, right[1], up[1], z[1], 0, right[2], up[2], z[2], 0, dot(right), dot(up), dot(z), 1],
    right,
    up,
  };
}

export function inverse(m) {
  const rows = [0, 1, 2, 3].map((r) => [0, 1, 2, 3].map((c) => m[c * 4 + r]).concat([0, 1, 2, 3].map((c) => (c === r ? 1 : 0))));
  for (let i = 0; i < 4; i += 1) {
    let best = i;
    for (let r = i + 1; r < 4; r += 1) if (Math.abs(rows[r][i]) > Math.abs(rows[best][i])) best = r;
    [rows[i], rows[best]] = [rows[best], rows[i]];
    const lead = rows[i][i];
    rows[i] = rows[i].map((v) => v / lead);
    for (let r = 0; r < 4; r += 1) {
      if (r !== i) {
        const share = rows[r][i];
        rows[r] = rows[r].map((v, c) => v - share * rows[i][c]);
      }
    }
  }
  const out = new Array(16);
  for (let r = 0; r < 4; r += 1) for (let c = 0; c < 4; c += 1) out[c * 4 + r] = rows[r][4 + c];
  return out;
}

export function halton(index, base) {
  let share = 1;
  let sum = 0;
  for (let i = index; i > 0; i = Math.floor(i / base)) {
    share /= base;
    sum += share * (i % base);
  }
  return sum;
}
