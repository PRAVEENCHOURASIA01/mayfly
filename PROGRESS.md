# Progress

## Current phase

Phase 2: gateway image with the Tor software, firewall and bridges.

## Gates

| Phase | Gate | Result |
| --- | --- | --- |
| 0 | CI green on all host targets | Passed on 2026-12-24 for macOS arm64, Linux x86_64, Linux arm64 and Windows x86_64 |
| 1 | Desktop reaches the gateway and nothing else | Passed on 2026-12-24 on macOS arm64 with HVF. [Evidence](docs/evidence/phase-1.md) |

## Where full machine tests can run

| Place | Hardware virtualization |
| --- | --- |
| Development Mac, arm64 | HVF |
| CI Linux x86_64 | KVM, after a permission step |
| CI Windows x86_64 | WHPX reports as available |
| CI Linux arm64, CI macOS | None, so machine tests are not run there |

## Not done

- The machines boot a minimal test system. The release images do not exist yet.
- None of the eight deciding tests has run against release images.
- A forced quit leaves an empty session folder in the temporary directory. Cleanup on the next launch belongs to Phase 4.
- Windows cannot yet tie a machine's life to `mayfly`, so it refuses to start one.

## Next step

Build the gateway image with mkosi, then run tests 1 to 3.
