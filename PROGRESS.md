# Progress

## Current phase

All phases are done. Version 0.1.0 is published.

## Gates

| Phase | Gate | Result |
| --- | --- | --- |
| 0 | CI green on all host targets | Passed on 2026-12-24 for macOS arm64, Linux x86_64, Linux arm64 and Windows x86_64 |
| 1 | Desktop reaches the gateway and nothing else | Passed on 2026-12-24 on macOS arm64 with HVF. [Evidence](docs/evidence/phase-1.md) |
| 2 | Tests 1 to 3 pass | Passed on 2026-12-24 on macOS arm64 with the gateway image and a minimal test desktop, directly and through obfs4 bridges. [Evidence](docs/evidence/phase-2.md). Passed the same day in CI on Linux x86_64 with KVM |
| 3 | Tests 4 to 6 pass | Passed on 2026-12-24 on macOS arm64 with the real desktop image. Tests 1 to 3 passed again with it. [Evidence](docs/evidence/phase-3.md) |
| 4 | Test 7 passes | Passed on 2026-12-24 on macOS arm64, together with every command, crashes, `mayfly update` and test 4 with the real program. [Evidence](docs/evidence/phase-4.md). Passed the same day in CI on Linux x86_64 with KVM |
| 5 | Every state shown is real, works at 80x24, `--no-anim` works | Passed on 2026-12-24 on macOS arm64. [Evidence](docs/evidence/phase-5.md) |
| 6 | Test 8 passes where hardware is available, the rest is labelled experimental | Passed on 2026-12-25 on macOS arm64, and in CI on Linux x86_64 with KVM and Windows x86_64 with WHPX. Every platform stays experimental. [Evidence](docs/evidence/phase-6.md) |
| 7 | Performance targets measured and published | Passed on 2026-12-25 on macOS arm64. [Evidence](docs/evidence/phase-7.md), [results](docs/PERFORMANCE.md) |
| 8 | Site live, install commands work, no third-party requests | Passed on 2026-12-25. [Evidence](docs/evidence/phase-8.md). The install commands work since 0.1.0 |
| 9 | No open high or critical finding, published as a self-review | Passed on 2026-12-25: 9 findings, 2 medium and 7 low, all fixed. [Self-review](docs/SELF-REVIEW.md) |
| 10 | Clean-machine install from the public command, all release files verify | Passed on 2026-12-25 on Linux x86_64, Windows x86_64 and macOS arm64. No session ran on the clean Mac, because it has no hardware virtualization. [Evidence](docs/evidence/phase-10.md) |

## Where full machine tests can run

| Place | Hardware virtualization |
| --- | --- |
| Development Mac, arm64 | HVF |
| CI Linux x86_64 | KVM, after a permission step |
| CI Windows x86_64 | WHPX |
| CI Linux arm64, CI macOS | None, so machine tests are not run there |

## Since the release

- 2026-12-25: a 30-second film on the website, made from recordings of real sessions. `film/make.sh` makes it again, and [DESIGN.md](docs/DESIGN.md) says what in it is recorded and what is drawn.

## Not done

- WebTunnel and conjure bridges are configured but not tested. obfs4, Snowflake and meek have been.
- `mayfly update` finds the published release through the Tor network. Updating from one published release to the next has only been tested with a local server, because there is only one release.
- `brew install` from the public tap has not been run.
- Stopping a session before sleep is tested in parts, not by putting a computer to sleep.
- No session has run on Linux arm64, or on a Linux or Windows computer with a real screen.

## Next step

Keep the release current: the workflow **Daily** prepares security updates, and the owner approves them, as [RELEASING.md](docs/RELEASING.md) describes.
