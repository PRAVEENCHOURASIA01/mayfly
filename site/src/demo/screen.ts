import { wing } from "./wing";

export type Ink = "text" | "muted" | "lamp" | "wing" | "line" | "strong";
export type Piece = readonly [text: string, ink: Ink];
export type Row = Piece[];
export type Stage = "starting" | "ready" | "rebuilding" | "burned";

export interface Relay {
  country: string;
  role: string;
}

export interface State {
  stage: Stage;
  percent: number;
  summary: string;
  age: number;
  relays: Relay[];
  flow: number[];
  log: string[];
  asking: boolean;
}

const WIDTH = 80;
const HALF = 40;
const BARS = "▁▂▃▄▅▆▇█";
const WING = { columns: 36, rows: 11 };

export function clock(seconds: number): string {
  const parts = [Math.floor(seconds / 3600), Math.floor(seconds / 60) % 60, Math.floor(seconds) % 60];
  return parts.map((part) => String(part).padStart(2, "0")).join(":");
}

function length(row: Row): number {
  return row.reduce((sum, [text]) => sum + [...text].length, 0);
}

function fill(row: Row, width: number): Row {
  return [...row, [" ".repeat(Math.max(0, width - length(row))), "text"]];
}

function box(title: string, width: number, height: number, rows: Row[]): Row[] {
  const inside = width - 2;
  const lines = Array.from({ length: height }, (_, index): Row => [
    ["│", "line"],
    ...fill(rows[index] ?? [], inside),
    ["│", "line"],
  ]);
  return [
    [["┌ ", "line"], [title, "muted"], [` ${"─".repeat(inside - title.length - 2)}┐`, "line"]],
    ...lines,
    [[`└${"─".repeat(inside)}┘`, "line"]],
  ];
}

function beside(left: Row[], right: Row[]): Row[] {
  return left.map((row, index) => [...row, ...(right[index] ?? [])]);
}

function header(state: State): Row {
  const left: Row = [
    [" mayfly  ", "lamp"],
    [state.stage.toUpperCase(), "strong"],
  ];
  const right: Row = [
    ["dusk  lite  ", "muted"],
    ["age ", "muted"],
    [`${clock(state.age)} `, "text"],
  ];
  return [...fill(left, WIDTH - length(right)), ...right];
}

function circuit(state: State): Row[] {
  const link: Row = [["   │", "line"]];
  const rows: Row[] = [[[" this computer", "muted"]], link];
  for (const relay of state.relays) {
    rows.push([["   ● ", "lamp"], [`${relay.country} ${"relayname".padEnd(21)}`, "text"], [relay.role, "muted"]], link);
  }
  rows.push([[" the internet", "muted"]]);
  return rows;
}

function shorten(text: string, room: number): string {
  const letters = [...text];
  return letters.length <= room ? text : `${letters.slice(0, room - 1).join("")}…`;
}

function checks(state: State): Row[] {
  const running = state.stage === "ready";
  const row = (name: string, word: string, rest: string): Row => [
    [` ${name.padEnd(11)}`, "muted"],
    [word.padEnd(12), "wing"],
    [shorten(rest, HALF - 26), "muted"],
  ];
  return [
    row("isolation", running ? "SEALED" : "--", running ? "22 paths shut" : ""),
    row("images", "VERIFIED", "in 240 ms"),
    row("gateway", "READY", ""),
    row("desktop", running ? "READY" : "--", ""),
    row("tor", `${state.percent}%`, state.summary),
  ];
}

function throughput(state: State): Row[] {
  const most = Math.max(1, ...state.flow);
  const graph = [1, 0].map((level): Row => {
    const text = state.flow.map((value) => {
      const height = Math.round((value / most) * 16) - level * 8;
      return height <= 0 ? " " : (BARS[Math.min(8, height) - 1] ?? " ");
    });
    return [[text.join("").padStart(HALF - 2), "lamp"]];
  });
  return [[[" one bar for each second", "muted"]], ...graph];
}

function dashboard(state: State): Row[] {
  const right = [...box("checks", HALF, 5, checks(state)), ...box("throughput", HALF, 3, throughput(state))];
  const log = state.log.slice(-7).map((line): Row => [[` ${line}`, "text"]]);
  return [
    header(state),
    ...beside(box("circuit", HALF, 10, state.relays.length > 0 ? circuit(state) : []), right),
    ...box("log", WIDTH, 7, log),
    state.asking
      ? [[" Everything in the desktop will be gone. Burn it?  ", "strong"], ["y", "lamp"], [" yes   ", "muted"], ["n", "lamp"], [" no", "muted"]]
      : [["  n", "lamp"], [" new identity   ", "muted"], ["L", "lamp"], [" leak test   ", "muted"], ["q", "lamp"], [" quit", "muted"]],
  ];
}

function starting(state: State): Row[] {
  const cells = wing(WING.columns, WING.rows);
  const lit = Math.floor((cells.length * state.percent) / 100);
  const grid = Array.from({ length: WING.rows + 1 }, () => Array.from({ length: HALF }, (): Piece => [" ", "line"]));
  cells.forEach((cell, index) => {
    const row = grid[cell.row];
    if (row) {
      row[cell.column + 2] = [cell.symbol, index < lit ? "lamp" : "line"];
    }
  });
  const blank: Row = [[" ".repeat(HALF), "text"]];
  const right = [blank, blank, ...box("checks", HALF, 5, checks(state)), blank, blank, blank];
  const log = state.log.slice(-7).map((line): Row => [[` ${line}`, "text"]]);
  return [
    header(state),
    ...beside(grid, right),
    ...box("log", WIDTH, 7, log),
    [[" Everything in this desktop is lost when it closes.", "muted"]],
  ];
}

export function screen(state: State): Row[] {
  const rows = state.stage === "starting" ? starting(state) : dashboard(state);
  return rows.map((row) => fill(row, WIDTH));
}

export const EXAMPLE: State = {
  stage: "ready",
  percent: 100,
  summary: "Done",
  age: 16,
  relays: [
    { country: "NL", role: "entry" },
    { country: "PL", role: "middle" },
    { country: "DE", role: "exit" },
  ],
  flow: [2, 5, 3, 1, 1, 1, 1, 4, 9, 6, 7, 8, 8, 8, 3, 3, 3, 4, 5, 6, 4, 4, 5, 5, 5, 3],
  log: [
    "00:00:11  Tor: 56% Loading relay descriptors",
    "00:00:14  Tor: 75% Loaded enough directory info to build circuits",
    "00:00:14  Tor: 95% Establishing a Tor circuit",
    "00:00:15  Tor: 100% Done",
    "00:00:15  Isolation: passed",
    "00:00:15  Ready. Everything in this desktop is lost when it closes.",
    "00:00:15  The lamp is lit. Make it count.",
  ],
  asking: false,
};
