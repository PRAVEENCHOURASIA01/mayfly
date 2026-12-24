type Point = readonly [number, number];
type Curve = readonly [Point, Point, Point, Point];

const ROOT: Point = [0.02, 0.74];
const EDGE: readonly Curve[] = [
  [ROOT, [0.2, 0.42], [0.58, 0.08], [0.93, 0.05]],
  [[0.93, 0.05], [1.02, 0.12], [0.97, 0.36], [0.84, 0.56]],
  [[0.84, 0.56], [0.7, 0.78], [0.48, 0.95], [0.3, 0.93]],
  [[0.3, 0.93], [0.17, 0.92], [0.08, 0.84], ROOT],
];
const VEINS: readonly Curve[] = [
  [ROOT, [0.24, 0.47], [0.6, 0.17], [0.96, 0.13]],
  [ROOT, [0.26, 0.54], [0.62, 0.29], [0.96, 0.27]],
  [ROOT, [0.27, 0.61], [0.6, 0.44], [0.91, 0.43]],
  [ROOT, [0.26, 0.68], [0.54, 0.59], [0.82, 0.59]],
  [ROOT, [0.23, 0.74], [0.46, 0.74], [0.68, 0.75]],
  [ROOT, [0.19, 0.79], [0.34, 0.84], [0.5, 0.88]],
];
const STEPS = 240;
const DOTS = [
  [0x01, 0x08],
  [0x02, 0x10],
  [0x04, 0x20],
  [0x40, 0x80],
] as const;

export interface Cell {
  column: number;
  row: number;
  symbol: string;
}

function along(curve: Curve, part: number): Point {
  const rest = 1 - part;
  const weights = [rest ** 3, 3 * rest * rest * part, 3 * rest * part * part, part ** 3];
  return [0, 1].map((axis) =>
    curve.reduce((sum, point, index) => sum + (point[axis] ?? 0) * (weights[index] ?? 0), 0),
  ) as unknown as Point;
}

export function wing(columns: number, rows: number): Cell[] {
  const dots = new Map<number, number>();
  for (const curve of [...EDGE, ...VEINS]) {
    for (let step = 0; step <= STEPS; step += 1) {
      const [x, y] = along(curve, step / STEPS);
      const across = Math.round(Math.min(1, Math.max(0, x)) * (columns * 2 - 1));
      const down = Math.round(Math.min(1, Math.max(0, y)) * (rows * 4 - 1));
      const place = Math.floor(down / 4) * columns + Math.floor(across / 2);
      dots.set(place, (dots.get(place) ?? 0) | (DOTS[down % 4]?.[across % 2] ?? 0));
    }
  }
  const reach = (cell: Cell) => Math.hypot(cell.column / columns - ROOT[0], cell.row / rows - ROOT[1]);
  return [...dots]
    .map(([place, value]) => ({
      column: place % columns,
      row: Math.floor(place / columns),
      symbol: String.fromCodePoint(0x2800 + value),
    }))
    .sort((one, other) => reach(one) - reach(other));
}
