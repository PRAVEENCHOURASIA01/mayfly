# Progress

## Current phase

Phase 4: full command line, supervisor, guest channel, export and crash cleanup.

## Gates

| Phase | Gate | Result |
| --- | --- | --- |
| 0 | CI green on all host targets | Passed on 2026-12-24 for macOS arm64, Linux x86_64, Linux arm64 and Windows x86_64 |
| 1 | Desktop reaches the gateway and nothing else | Passed on 2026-12-24 on macOS arm64 with HVF. [Evidence](docs/evidence/phase-1.md) |
| 2 | Tests 1 to 3 pass | Passed on 2026-12-24 on macOS arm64 with the gateway image and a minimal test desktop, directly and through obfs4 bridges. [Evidence](docs/evidence/phase-2.md). Passed the same day in CI on Linux x86_64 with KVM |
| 3 | Tests 4 to 6 pass | Passed on 2026-12-24 on macOS arm64 with the real desktop image. Tests 1 to 3 passed again with it. [Evidence](docs/evidence/phase-3.md) |

## Where full machine tests can run

| Place | Hardware virtualization |
| --- | --- |
| Development Mac, arm64 | HVF |
| CI Linux x86_64 | KVM, after a permission step |
| CI Windows x86_64 | WHPX reports as available |
| CI Linux arm64, CI macOS | None, so machine tests are not run there |

## Not done

- Tests 4 and 5 ran through the test harness. Repeat them with `mayfly up` and `mayfly burn` once those exist.
- `keys/release.pub` is empty. The owner must create the signing key before a released build can start a session. Until then only test keys are used.
- Snowflake, meek, WebTunnel and conjure bridges are configured but not tested. Only obfs4 has been.
- A forced quit leaves an empty session folder in the temporary directory. Cleanup on the next launch belongs to Phase 4.
- Windows cannot yet tie a machine's life to `mayfly`, so it refuses to start one.
- The desktop uses default program themes. The visual design belongs to Phase 5.

## Next step

Build the guest agent and its channel, then the supervisor and the commands that use it.
