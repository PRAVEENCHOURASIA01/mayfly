# Progress

## Current phase

Phase 3: desktop image, read-only root, memory-only writes and signatures.

## Gates

| Phase | Gate | Result |
| --- | --- | --- |
| 0 | CI green on all host targets | Passed on 2026-12-24 for macOS arm64, Linux x86_64, Linux arm64 and Windows x86_64 |
| 1 | Desktop reaches the gateway and nothing else | Passed on 2026-12-24 on macOS arm64 with HVF. [Evidence](docs/evidence/phase-1.md) |
| 2 | Tests 1 to 3 pass | Passed on 2026-12-24 on macOS arm64 with the gateway image and a minimal test desktop, directly and through obfs4 bridges. [Evidence](docs/evidence/phase-2.md) |

## Where full machine tests can run

| Place | Hardware virtualization |
| --- | --- |
| Development Mac, arm64 | HVF |
| CI Linux x86_64 | KVM, after a permission step |
| CI Windows x86_64 | WHPX reports as available |
| CI Linux arm64, CI macOS | None, so machine tests are not run there |

## Not done

- The desktop image does not exist yet, so tests 1 to 3 used a minimal test desktop. They must be repeated with the real one.
- Snowflake, meek, WebTunnel and conjure bridges are configured but not tested. Only obfs4 has been.
- Nothing is signed yet.
- A forced quit leaves an empty session folder in the temporary directory. Cleanup on the next launch belongs to Phase 4.
- Windows cannot yet tie a machine's life to `mayfly`, so it refuses to start one.

## Next step

Build the desktop image, then the signed manifest, then run tests 4 to 6.
