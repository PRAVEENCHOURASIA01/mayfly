# Design

One identity covers the terminal interface, the guest desktop and the website. This document was written before the first of them was built.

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

Terminals without 24-bit colour get the nearest of the 256 standard colours, which a second test checks. With `NO_COLOR` set, the interface uses bold, dim and reversed text only.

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
 mayfly  READY                                    dusk  lite  HVF  age 00:00:16
┌ circuit ─────────────────────────────┐┌ checks ──────────────────────────────┐
│ this computer                        ││ isolation  SEALED      22 paths shut │
│   │                                  ││ images     VERIFIED    in 257 ms     │
│   ● NL relayname             entry   ││ memory     NOT LOCKED  enter for why │
│   │                                  ││ gateway    READY       137/512 MiB   │
│   ● PL relayname             middle  ││ desktop    READY       206/2048 MiB  │
│   │                                  ││ tor        100%        Done          │
│   ● DE relayname             exit    │└──────────────────────────────────────┘
│   │                                  │┌ throughput ──────────────────────────┐
│ the internet                         ││ in 4.8 KB/s     out 5.3 KB/s         │
│                                      ││               ▂█▆                    │
│                                      ││▆  ▁       ▂▇▆████▂▂▂▂▃▄▆▄▄▅▅▅▂       │
└──────────────────────────────────────┘└──────────────────────────────────────┘
┌ log ─────────────────────────────────────────────────────────────────────────┐
│ 00:00:11  Tor: 56% Loading relay descriptors                                 │
│ 00:00:12  Tor: 58% Loading relay descriptors                                 │
│ 00:00:14  Tor: 75% Loaded enough directory info to build circuits            │
│ 00:00:14  Tor: 95% Establishing a Tor circuit                                │
│ 00:00:15  Tor: 100% Done                                                     │
│ 00:00:15  Ready. Everything in this desktop is lost when it closes.          │
│ 00:00:15  The lamp is lit. Make it count.                                    │
└──────────────────────────────────────────────────────────────────────────────┘
 : command   n new identity   L leak test   t theme   ? help   q quit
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
| Session is ready | The lamp is lit. Make it count. |
| Quit question | Everything in the desktop will be gone. That is the idea. Burn it? |
| After 24 hours | A day old. Most adult mayflies do not get this far. |
| Unknown command | Never heard of it. Press ? for the ones that exist. |

Warnings and errors have no jokes. They say what happened, what it means and what to do.

The interface never says that anyone is invisible, untraceable or safe.

## Film

The film on the website is 30 seconds long and tells one session: the lamp, the start, the desktop, the one way out, the burn. `film/` holds everything it is made from, and `film/make.sh` makes it again with Chrome, Python with NumPy, and ffmpeg.

- The dashboard is a recording of the real program, sped up about 3.5 times. The names of the relays are replaced by `relayname`
- The windows, the wallpaper and the panel are screenshots of the real desktop at twice its normal density. The film moves the windows apart and lets them fly in
- 38 milliseconds is one measured burn on a MacBook. The film says so on screen, and that the embers are for show
- The water, the wing and the embers are drawn. The lamp and the embers are the only sources of light, so they are the one place where something glows
- The onion logo is not used as a picture of its own. The last screen has the audit notice and the trademark notice
- `film/sound.py` calculates the music and every sound. No recording or sample of anyone else is used

## Guest desktop

- Ground and Panel for windows. The focused window has a Lamp border and title, the others Line and Muted
- The wing as wallpaper, drawn in Line on Panel so that windows stay readable. One lamp is lit at its root. A unit test checks that it has the same curves as the wing in the terminal
- Always Dusk, the same for everyone. `--theme` changes the terminal interface only, so that it cannot tell two people's desktops apart
- Tor Browser is not themed or changed in any way. The GTK theme reaches programs through one variable, and `open-browser` removes it. A test checks that, and that web pages cannot see the added fonts
- The terminal adds a blue, a violet and a sky colour for programs that ask for them. They have no meaning in Mayfly itself
