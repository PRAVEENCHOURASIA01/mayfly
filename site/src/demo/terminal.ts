import { type Row, type State, clock, screen } from "./screen";
import { wing } from "./wing";

type Order = "up" | "newid" | "leaktest" | "burn" | "yes" | "no";

const PROGRESS: readonly (readonly [number, string])[] = [
  [5, "Connecting to a relay"],
  [14, "Handshaking with a relay"],
  [25, "Asking for networkstatus consensus"],
  [40, "Loading authority key certs"],
  [56, "Loading relay descriptors"],
  [75, "Loaded enough directory info to build circuits"],
  [95, "Establishing a Tor circuit"],
  [100, "Done"],
];
const COUNTRIES = ["NL", "DE", "SE", "FR", "PL", "FI", "CH", "RO", "LU", "AT"];
const ROLES = ["entry", "middle", "exit"];
const STEP_MS = 520;
const EMBERS_MS = 600;
const calm = matchMedia("(prefers-reduced-motion: reduce)");

function markup(rows: Row[]): DocumentFragment {
  const page = document.createDocumentFragment();
  rows.forEach((row, index) => {
    for (const [text, ink] of row) {
      const piece = document.createElement("span");
      piece.className = ink;
      piece.textContent = text;
      page.append(piece);
    }
    if (index + 1 < rows.length) {
      page.append("\n");
    }
  });
  return page;
}

class Terminal extends HTMLElement {
  private state: State | null = null;
  private steps: number[] = [];
  private display!: HTMLElement;
  private spoken!: HTMLElement;
  private readonly buttons = new Map<Order, HTMLButtonElement>();

  connectedCallback(): void {
    const display = this.querySelector<HTMLElement>("[data-screen]");
    const spoken = this.querySelector<HTMLElement>("[data-spoken]");
    if (!display || !spoken) {
      return;
    }
    this.display = display;
    this.spoken = spoken;
    for (const button of this.querySelectorAll<HTMLButtonElement>("button[data-order]")) {
      const order = button.dataset["order"] as Order;
      this.buttons.set(order, button);
      button.addEventListener("click", () => this.obey(order));
    }
    display.addEventListener("keydown", (event) => this.press(event));
    this.classList.add("alive");
    this.offer("up");
    setInterval(() => this.tick(), 1000);
  }

  private later(delay: number, step: () => void): void {
    this.steps.push(window.setTimeout(step, delay));
  }

  private forget(): void {
    this.steps.forEach((step) => clearTimeout(step));
    this.steps = [];
  }

  private say(text: string): void {
    this.spoken.textContent = text;
  }

  private write(line: string): void {
    this.state?.log.push(`${clock(this.state.age)}  ${line}`);
  }

  private offer(...orders: Order[]): void {
    const focused = document.activeElement;
    for (const [order, button] of this.buttons) {
      button.hidden = !orders.includes(order);
    }
    if (focused instanceof HTMLButtonElement && focused.hidden && this.contains(focused)) {
      const next = orders.map((order) => this.buttons.get(order)).find(Boolean);
      next?.focus();
    }
  }

  private prompt(before: Row[]): void {
    this.state = null;
    const rows: Row[] = [...before, [["$ ", "muted"], ["mayfly up", "text"], [" ", "text"], ["█", "lamp"]]];
    this.display.replaceChildren(markup(rows));
    this.offer("up");
  }

  private draw(): void {
    if (this.state) {
      this.display.replaceChildren(markup(screen(this.state)));
    }
  }

  private tick(): void {
    const state = this.state;
    if (!state || state.stage === "burned" || document.hidden) {
      return;
    }
    state.age += 1;
    if (state.stage === "ready" && !calm.matches) {
      state.flow = [...state.flow, Math.round(Math.random() * 9)].slice(-36);
    }
    this.draw();
  }

  private press(event: KeyboardEvent): void {
    if (event.metaKey || event.ctrlKey || event.altKey) {
      return;
    }
    const orders: Record<string, Order> = this.state?.asking
      ? { y: "yes", n: "no", Escape: "no" }
      : this.state
        ? { n: "newid", L: "leaktest", q: "burn" }
        : { Enter: "up" };
    const order = orders[event.key];
    if (order && this.buttons.get(order)?.hidden === false) {
      event.preventDefault();
      this.obey(order);
    }
  }

  private obey(order: Order): void {
    switch (order) {
      case "up":
        return this.up();
      case "newid":
        return this.renew();
      case "leaktest":
        return this.probe();
      case "burn":
        return this.ask(true);
      case "no":
        return this.ask(false);
      case "yes":
        return this.burn();
    }
  }

  private up(): void {
    this.forget();
    this.state = { stage: "starting", percent: 0, summary: "Starting", age: 0, relays: [], flow: [], log: [], asking: false };
    this.write("Images: signature and hashes checked.");
    this.write("Gateway: started.");
    this.write("Desktop: started.");
    this.say("Simulation: a session is starting.");
    this.offer();
    this.draw();
    PROGRESS.forEach(([percent, summary], index) => {
      this.later((index + 1) * STEP_MS, () => {
        if (this.state) {
          Object.assign(this.state, { percent, summary });
          this.write(`Tor: ${percent}% ${summary}`);
          this.draw();
        }
      });
    });
    this.later((PROGRESS.length + 1) * STEP_MS, () => this.ready("The lamp is lit. Make it count."));
  }

  private ready(last: string): void {
    if (!this.state) {
      return;
    }
    const countries = [...COUNTRIES].sort(() => Math.random() - 0.5);
    this.state.relays = ROLES.map((role, index) => ({ role, country: countries[index] ?? "--" }));
    this.state.stage = "ready";
    this.write("Isolation: passed.");
    this.write("Ready. Everything in this desktop is lost when it closes.");
    this.write(last);
    this.say("Simulation: the session is ready.");
    this.offer("newid", "leaktest", "burn");
    this.draw();
  }

  private renew(): void {
    if (!this.state) {
      return;
    }
    this.state.stage = "rebuilding";
    this.state.relays = [];
    this.write("Rebuilding the desktop with new circuits.");
    this.say("Simulation: the desktop is being rebuilt.");
    this.offer();
    this.draw();
    this.later(STEP_MS * 4, () => this.ready("New desktop, new circuits."));
  }

  private probe(): void {
    this.write("Isolation: every path around the gateway is shut.");
    this.say("Simulation: the leak test passed.");
    this.draw();
  }

  private ask(open: boolean): void {
    if (!this.state) {
      return;
    }
    this.state.asking = open;
    this.say(open ? "Everything in the desktop will be gone. That is the idea. Burn it?" : "The session goes on.");
    this.offer(...(open ? (["yes", "no"] as const) : (["newid", "leaktest", "burn"] as const)));
    this.draw();
  }

  private burn(): void {
    this.forget();
    this.state = null;
    this.offer();
    this.say("Simulation: burned. Both machines have stopped.");
    const farewell: Row[] = [[["Burned. Both machines have stopped.", "text"]], [["", "text"]]];
    if (calm.matches) {
      this.prompt(farewell);
      return;
    }
    const cells = wing(60, 18);
    const started = performance.now();
    let burning = true;
    const frame = (now: number) => {
      if (burning) {
        this.display.replaceChildren(markup(this.embers(cells, Math.max(0, now - started) / EMBERS_MS)));
        requestAnimationFrame(frame);
      }
    };
    requestAnimationFrame(frame);
    this.later(EMBERS_MS, () => {
      burning = false;
      this.prompt(farewell);
    });
  }

  private embers(cells: ReturnType<typeof wing>, part: number): Row[] {
    const grid = Array.from({ length: 24 }, () => Array.from({ length: 80 }, () => " "));
    cells.forEach((cell, index) => {
      const age = Math.max(0, (part - (1 - index / cells.length) * 0.55) / 0.45);
      const column = Math.round(cell.column + 10 + ((((index * 7919) % 7) / 3) - 1) * age * 5);
      const row = Math.round(cell.row + 3 - age * 7);
      const line = grid[row];
      if (age < 1 && line && column >= 0 && column < 80) {
        line[column] = age === 0 ? cell.symbol : age < 0.4 ? "⠶" : age < 0.7 ? "⠢" : "⠂";
      }
    });
    return grid.map((line): Row => [[line.join(""), "lamp"]]);
  }
}

customElements.define("mayfly-terminal", Terminal);
