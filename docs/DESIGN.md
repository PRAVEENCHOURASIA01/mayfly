# Design

One identity covers the terminal interface, the guest desktop and the website. This document was written before any of them were built.

## Idea

An adult mayfly has no working mouth. It never eats. Many species get one evening over the water, use all of it, and are gone by morning. A Mayfly session is the same: brilliant, brief, and leaving nothing behind.

So the scene is a river at dusk with one lamp lit. The background is the colour of the water after sunset. The lamp is the live session. The wing is what the lamp shines through.

What this rules out:

- Green on black, falling characters, skulls, hoods and padlocks
- Neon gradients, glows and glass panels
- Any decoration that looks like a measurement

## Colour

Each colour has one job, in all three places. A colour never carries a meaning alone: a word always says the same thing.

| Name | Job |
| --- | --- |
| Ground | The background |
| Panel | A raised area, such as a dialog or the selected line |
| Line | Borders and rules. Never text |
| Text | Everything you read |
| Muted | Labels and times |
| Lamp | The live session: the wordmark, the focus, the key you can press |
| Wing | Proven good: a check that passed |
| Warn | Needs your attention |
| Alarm | Broken or dangerous. Used for nothing else |

### Themes

| | Dusk, the default | Nymph | Dawn |
| --- | --- | --- | --- |
| Scene | The river after sunset | Under the water, before the wings | The morning after, for light terminals |
| Ground | `#14101C` | `#07161B` | `#F6EFE6` |
| Panel | `#1E1829` | `#0D2229` | `#EBE0D3` |
| Line | `#4A3F5E` | `#2C4E57` | `#B9A897` |
| Text | `#F1E8DC` | `#DDEBE6` | `#241B2F` |
| Muted | `#A499B5` | `#86A3A6` | `#62566F` |
| Lamp | `#FFB454` | `#F2A65A` | `#9A4A00` |
| Wing | `#8FE3D0` | `#7CC7F2` | `#006B5E` |
| Warn | `#FFD23F` | `#FFD23F` | `#7A5600` |
| Alarm | `#FF6B78` | `#FF7A7A` | `#B3142B` |

The lowest contrast of any text colour, on Ground or on Panel, is 6.3 in Dusk, 6.1 in Nymph and 4.8 in Dawn. WCAG AA asks for 4.5. A unit test in the terminal interface recalculates this for every pair.

Terminals without 24-bit colour get the nearest of the 256 standard colours. With `NO_COLOR` set, the interface uses bold, dim and reversed text only.

## Type

| Place | Typeface |
| --- | --- |
| Terminal interface | Whatever the terminal uses |
| Guest desktop | B612 Mono for the terminal, editor and panel. B612 for menus and windows |
| Website | B612 and B612 Mono, served from the site itself |

Airbus commissioned B612 for cockpit screens, where a misread character matters. That is the right voice for a console that reports facts. Debian packages both faces as `fonts-b612`.

Rules:

- Measurements are always in the mono face, with a fixed width, so they do not jump.
- Panel titles are plain lowercase words. No wide letter spacing, no numbering.
- States that matter are capitals: `SEALED`, `NOT LOCKED`, `FAILED`. Nothing else is.

## The wing

The signature drawing is a single mayfly wing: a long front edge, and veins that fan out from the root.

In the terminal it has a job. While a session starts, the wing fills from the root to the tip, and the filled part is the Tor software's own bootstrap percentage. At 45 percent, 45 percent of the wing's cells are lit. When the session burns, the machines are killed first. Then the same wing comes apart from the tip and drifts up as embers.

On the desktop the wing is the wallpaper. On the website it is the opening drawing and carries the diagram of the two machines.

## Terminal interface

### Layout at 80 by 24

```text
 mayfly  READY                                   dusk  full  HVF  age 00:14:22
┌ circuit ──────────────────────────────┐┌ checks ─────────────────────────────┐
│ this computer                         ││ isolation  SEALED      26 probes    │
│   │                                   ││ images     VERIFIED    0.1.0        │
│ ● DE  relayname           entry       ││ memory     NOT LOCKED  why: enter   │
│   │                                   ││ gateway    READY       212/512 MiB  │
│ ● NL  relayname           middle      ││ desktop    READY       911/2048 MiB │
│   │                                   ││ tor        100%        Done         │
│ ● US  relayname           exit        │└─────────────────────────────────────┘
│   │                                   │┌ throughput ─────────────────────────┐
│ the web                               ││ ▁▂▅▇▃▁▁▂▃                           │
└───────────────────────────────────────┘└─────────────────────────────────────┘
┌ log ─────────────────────────────────────────────────────────────────────────┐
│ 00:00:03  Desktop: ready 3.2 s after the start.                              │
└──────────────────────────────────────────────────────────────────────────────┘
 : command   n new identity   l leak test   ? help   q quit
```

Larger windows give the extra room to the log and the throughput history. A window below 80 by 24 gets one line that says so, and the session goes on.

### Where each value comes from

| Shown | Source |
| --- | --- |
| Stage | The supervisor's own state |
| Age | This computer's monotonic clock since `mayfly up` |
| Circuit | The Tor software's `circuit-status` and its country database, through the guest channel |
| Throughput | The Tor software's `traffic/read` and `traffic/written` counters. The graph has one bar for each report |
| Isolation | The probes, and this computer's own count of connections |
| Images | The signature and hash checks before boot |
| Memory | QEMU's option, then `/proc/<pid>/status` on Linux |
| Gateway and desktop memory | `/proc/meminfo` in each machine |
| Log | Events and notices from the supervisor |

A value that is not known yet is shown as `--`, never as zero.

### Keys

| Key | Action |
| --- | --- |
| `h` `l`, arrows, `Tab` | Move between panels |
| `j` `k`, arrows, `g` `G` | Move inside a panel |
| `Enter` | Open the panel, for example to read every probe |
| `Esc` | Close it |
| `n` | New identity, after a question |
| `L` | Run the leak test |
| `t` | Next theme |
| `:` | Command palette |
| `?` | Help |
| `q`, `Ctrl+C` | Quit, after a question. A second `Ctrl+C` burns at once |

`:burn` and `:q!` never ask.

### Movement

- Nothing moves unless a real event moved it, apart from the burn.
- The burn animation lasts 0.6 seconds at most, starts only after both machines have stopped, and any key ends it.
- `--no-anim` removes it. `NO_COLOR` does not, because it is about colour.

## Voice

Short sentences. Dry, a little amused, never cute about danger.

| Situation | Text |
| --- | --- |
| Session is ready | The lamp is lit. Nothing in here survives you. |
| Quit question | Everything in the desktop will be gone. That is the idea. Burn it? |
| After 24 hours | A day old. Most adult mayflies do not get this far. |
| Unknown command | Never heard of it. Press ? for the ones that exist. |

Warnings and errors have no jokes. They say what happened, what it means and what to do.

The interface never says that anyone is invisible, untraceable or safe.

## Guest desktop

- Ground and Panel for windows, Lamp for the focused title bar, Line for the others
- The wing as wallpaper, low in contrast so that icons and windows stay readable
- The same look for everyone. Tor Browser is not themed or changed in any way
