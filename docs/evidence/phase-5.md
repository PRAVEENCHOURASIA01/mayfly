# Phase 5 evidence: dashboard and guest theme

Run on 2026-12-24 on the development Mac (Apple M5, macOS 27.3, QEMU 11.2.0, HVF) with quick-compression images. The program was built with the `diagnostics` feature, which trusts a throwaway test key and hides the desktop window.

## The dashboard in real terminals

`scripts/console_test.py` runs `mayfly up --lite` in terminals of 80 by 24 and reads the screen. "Values" are compared with `mayfly status --json` from just before and just after the screen was read, and count only when both agree.

```text
PASS  speed, the dashboard is visible in under 300 ms: 50 43 41 42 36 ms in five starts
PASS  dashboard, the first screen shows the start
PASS  dashboard, the Tor percentage is the real one: 0%
PASS  dashboard, the dashboard at 80 by 24 equals `mayfly status --json`: 13 values
PASS  dashboard, it fills 80 by 24 and no more: 24 lines
PASS  dashboard, enter opens the evidence
PASS  dashboard, L runs the leak test
PASS  dashboard, n replaces only the desktop: 1 new machine
PASS  dashboard, the dashboard after a new identity equals `mayfly status --json`: 13 values
PASS  dashboard, the machines die before the animation ends: machines gone after 16 ms, program ended after 641 ms, exit 0
PASS  dashboard, the last line stays in the terminal
PASS  --no-anim with NO_COLOR, no color code is sent: styles used: 0 1 2
PASS  --no-anim with NO_COLOR, the dashboard equals `mayfly status --json`: 13 values
PASS  --no-anim with NO_COLOR, a small window says what it needs: the session went on
PASS  --no-anim with NO_COLOR, a large window works: 132 by 40
PASS  --no-anim with NO_COLOR, one ctrl+c only asks
PASS  --no-anim with NO_COLOR, a second one burns, without an animation: program ended after 27 ms
PASS  closed window, both machines die with it: after 43 ms
PASS  closed window, the session folder is gone
```

The five starts are timed after the program has run once. The very first run of a newly built program took about 0.6 s longer on this Mac, also for `mayfly --version`, while using no processor time.

## Problem found and fixed

Closing the terminal window left both machines running with the first version of the dashboard. [Decision 38](../DECISIONS.md#38-keys-are-read-on-their-own-thread) explains the cause. `closed window` above is the test for it.

## Guest theme

Two real desktop sessions ran `scripts/desktop_test.sh`:

```text
PASS  desktop drawn: 5.1 s after start
PASS  Tor Browser's files match the signed download: 541c64379a023a468ef90936184ae391c468f6f3a874dac416a545ecc3b2e96d  - / status 0
PASS  test 6, the page size is one of Tor Browser's rounded sizes: KIT rounded yes 1400x700
PASS  test 6, pages cannot tell which fonts the desktop has: KIT fonts hidden
PASS  Tor Browser is not themed: 0
PASS  test 6, every first start of Tor Browser gives the same window size, before it rounds the page: 1440x735 1440x735 1440x735 1440x735 1440x735 1440x735 1440x735 1440x735
PASS  the program list stays open: 1 / status 0
PASS  thunar comes to the front: status 0
PASS  mousepad comes to the front: status 0
PASS  xarchiver comes to the front: status 0
PASS  foot comes to the front: status 0
PASS  foot stays open: 1 / status 0
PASS  thunar stays open: 1 / status 0
PASS  mousepad stays open: 1 / status 0
PASS  zathura stays open: 1 / status 0
PASS  imv stays open: 1 / status 0
PASS  xarchiver stays open: 1 / status 0
PASS  the other programs are themed: 1
PASS  desktop drawn: 5.1 s after start
PASS  Tor Browser's files match the signed download: 541c64379a023a468ef90936184ae391c468f6f3a874dac416a545ecc3b2e96d  - / status 0
PASS  test 6, the page size is one of Tor Browser's rounded sizes: KIT rounded yes 1400x700
PASS  test 6, pages cannot tell which fonts the desktop has: KIT fonts hidden
PASS  Tor Browser is not themed: 0
PASS  test 6, every first start of Tor Browser gives the same window size, before it rounds the page: 1440x735 1440x735 1440x735 1440x735 1440x735 1440x735 1440x735 1440x735
PASS  the program list stays open: 1 / status 0
PASS  thunar comes to the front: status 0
PASS  mousepad comes to the front: status 0
PASS  xarchiver comes to the front: status 0
PASS  foot comes to the front: status 0
PASS  foot stays open: 1 / status 0
PASS  thunar stays open: 1 / status 0
PASS  mousepad stays open: 1 / status 0
PASS  zathura stays open: 1 / status 0
PASS  imv stays open: 1 / status 0
PASS  xarchiver stays open: 1 / status 0
PASS  the other programs are themed: 1
PASS  test 6, both sessions look the same: 11 facts
```

Unit tests check that the guest's configuration files contain only colours of the Dusk theme, apart from the terminal's three extra ones, that every colour of its terminal has a contrast of at least 4.5, and that the wallpaper has the same curves as the wing in the terminal.

## Every other test, run again with the new images

```text
PASS  desktop: 151 checks in 75 s
PASS  commands: 55 checks in 45 s
PASS  updates: 22 checks in 26 s
PASS  signatures: 14 checks in 25 s
PASS  cycles: 11 checks in 62 s
PASS  marker: 6 checks in 52 s
PASS  dashboard: 19 checks in 63 s
```
