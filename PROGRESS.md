# Progress

## Current phase

Phase 0: repository, threat model, decisions and CI.

## Done

| Item | Evidence |
| --- | --- |
| Name check | `docs/DECISIONS.md`, entry 1 |
| Threat model, limitations, architecture and test plan | `docs/` |
| `mayfly doctor` with platform, virtualization, QEMU and memory checks | 8 unit tests pass; run on macOS arm64 |
| Parallel local checks | `scripts/check.sh` |

## Not done

- No virtual machine code exists yet.
- None of the eight deciding tests has run.

## Next step

Phase 1: boot two QEMU machines with the private link on the development Mac, and prove that the desktop reaches the gateway and nothing else.
