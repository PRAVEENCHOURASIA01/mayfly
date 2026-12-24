# Progress

## Current phase

Phase 8: the website, and phase 9: the self-review. Both are built and wait for their last checks.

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

## Where full machine tests can run

| Place | Hardware virtualization |
| --- | --- |
| Development Mac, arm64 | HVF |
| CI Linux x86_64 | KVM, after a permission step |
| CI Windows x86_64 | WHPX |
| CI Linux arm64, CI macOS | None, so machine tests are not run there |

## Not done

- `keys/release.pub` is empty. The owner must create the signing key before a released build can start a session. Until then only test keys are used.
- WebTunnel and conjure bridges are configured but not tested. obfs4, Snowflake and meek have been.
- `mayfly update` has been tested against a local server and through the Tor network, but not against a published release, because none exists.
- Stopping a session before sleep is tested in parts, not by putting a computer to sleep.
- No session has run on Linux arm64, or on a Linux or Windows computer with a real screen.
- The release workflow has never run to its end, because it needs the owner's key and approval.

## Next step

1. Publish the website and check it at its public address.
2. The owner creates the signing key and stores it, as [RELEASING.md](docs/RELEASING.md) describes.
3. Start the workflow **Release** for 0.1.0. The owner approves it. Then install from the public command on a clean machine and verify every file.
