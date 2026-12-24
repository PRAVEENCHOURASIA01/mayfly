# Phase 10: release 0.1.0

[Mayfly 0.1.0](https://github.com/PRAVEENCHOURASIA01/mayfly/releases/tag/v0.1.0) was published on 2026-12-25 by [this run](https://github.com/PRAVEENCHOURASIA01/mayfly/actions/runs/51678460387), after the owner approved it.

## Published files

[This run](https://github.com/PRAVEENCHOURASIA01/mayfly/actions/runs/51684174354) downloaded the release on a clean machine. The three signatures are good, and 20 of 20 files match their hash and their build attestation.

Before the approval, the same files were downloaded and compared with the list. The arm64 images cannot run in CI, so the machine tests ran with them on the development Mac. One web request through the Tor network was cut off in the first round of the desktop test. The second round passed all 153 checks.

## The public command on clean machines

```text
Linux x86_64, KVM
PASS  the public command installs Mayfly: exit 0
PASS  the images verify: Release 0.1.0 (2026122422) for x86-64 with Tor Browser 16.0.4 is signed by a trusted key and complete.
PASS  a session becomes ready: Isolation: passed, 26 probes
PASS  leaktest passes
PASS  burn ends it
PASS  update finds the same release: through the Tor network
PASS  uninstall removes it: Mayfly has been removed.

Windows x86_64, WHPX: the same checks pass

macOS arm64
PASS  the public command installs Mayfly: exit 0
PASS  the images verify: Release 0.1.0 (2026122422) for arm64 with Tor Browser 16.0.4 is signed by a trusted key and complete.
SKIP  a session: this machine offers no hardware virtualization
PASS  uninstall removes it: Mayfly has been removed.
```

`brew install` from the public tap has not been run. CI installed and removed the same formula with a local server, and the hash in it is that of the published file.

## Two runs that were not published

- The first run stopped after signing. GitHub refused the parts list because it had no serial number. The list has one now, and the run checks for it before it asks for the approval.
- The second run was stopped because one start of Tor Browser had another window size. [Decision 36](../DECISIONS.md) describes the cause and the fix.
