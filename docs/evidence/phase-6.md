# Phase 6 evidence: Linux, Windows and installers

Run on 2026-12-24 and 2026-12-25. Linux and Windows ran on GitHub's machines (ubuntu-24.04 with KVM, windows-2025 with WHPX), in [this run](https://github.com/PRAVEENCHOURASIA01/mayfly/actions/runs/51646187328). One Linux suite failed there, because the first window took longer than the limit of 5 seconds. With the limit raised, [the next run](https://github.com/PRAVEENCHOURASIA01/mayfly/actions/runs/51647816514) passed every suite on both systems. The machines are virtual machines themselves, so both platforms stay experimental until the suite passes on a real computer.

`scripts/install_test.py` makes two releases with a throwaway key, serves them on the loopback address, and runs the public one-line command in a real terminal.

## Test 8 on Linux x86_64 with KVM

```text
PASS  a dry run explains itself: Dry run: nothing was changed.
PASS  a dry run downloads and changes nothing: 0 requests, 0 files
PASS  without a terminal it asks for --yes and does nothing: install.sh: there is no terminal to ask in. Use --yes, or --dry-run to see each step
PASS  a changed manifest is refused: install.sh: the release is not signed with Mayfly's key. Nothing was installed
PASS  a manifest signed by another key is refused: exit 1
PASS  a program with one changed bit is refused: exit 1, install.sh: the program does not match the signed release. Nothing was installed
PASS  the public command installs Mayfly: exit 0
PASS  the program is the one in the release
PASS  the manual pages are found
PASS  a second run is safe and downloads only the signed manifest: exit 0, 2 requests
PASS  the installed images verify: Release 0.1.0-one (1) for x86-64 with Tor Browser 16.0.4 is signed by a trusted key and complete. Checked in 512 ms.
PASS  doctor finds what a session needs: exit 0, No check can prove that a computer is free of malware or monitoring. If your safety depends on it, use Tails from a USB drive on hardware you trust.
PASS  the installed program starts a session: Isolation: passed, 26 probes in 3144 ms.
PASS  and burns it: Burned in 51 ms.
PASS  update installs the next release: Images 0.1.0-two (2) with Tor Browser 16.0.4 are verified and installed.
PASS  the new images verify: Release 0.1.0-two (2) for x86-64 with Tor Browser 16.0.4 is signed by a trusted key and complete. Checked in 525 ms.
PASS  uninstall --dry-run removes nothing
PASS  uninstall removes every file: Mayfly has been removed.
```

## Test 8 on Windows x86_64 with WHPX

```text
PASS  a dry run explains itself: Dry run: nothing was changed.
PASS  a dry run downloads and changes nothing: 0 requests, 0 files
PASS  a changed manifest is refused: exit 1
PASS  a manifest signed by another key is refused: exit 1
PASS  a program with one changed bit is refused: exit 1, Starting package install...
PASS  the public command installs Mayfly: exit 0
PASS  the program is the one in the release
PASS  the installer leaves the PowerShell session as it was
PASS  the program is on the PATH
PASS  a second run is safe and downloads only the signed manifest: exit 0, 2 requests
PASS  the installed images verify: Release 0.1.0-one (1) for x86-64 with Tor Browser 16.0.4 is signed by a trusted key and complete. Checked in 485 ms.
PASS  doctor finds what a session needs: exit 0, No check can prove that a computer is free of malware or monitoring. If your safety depends on it, use Tails from a USB drive on hardware you trust.
PASS  the installed program starts a session: Isolation: passed, 26 probes in 3227 ms.
PASS  and burns it: Burned in 135 ms.
PASS  update installs the next release: Images 0.1.0-two (2) with Tor Browser 16.0.4 are verified and installed.
PASS  the new images verify: Release 0.1.0-two (2) for x86-64 with Tor Browser 16.0.4 is signed by a trusted key and complete. Checked in 471 ms.
PASS  uninstall --dry-run removes nothing
PASS  uninstall removes every file: Mayfly has been removed.
PASS  the PATH is as it was before
```

## Every command on Windows x86_64 with WHPX

```text
PASS  Hardware virtualization: WHPX is available
PASS  QEMU: version 11.2 at C:\Program Files\qemu\qemu-system-x86_64.exe
PASS  Memory: 12.4 GB available of 16.0 GB, enough for a full session
PASS  Screen capture: none of the well-known screen recording or sharing programs is running
PASS  doctor finds what a session needs: exit 0
PASS  the images verify: Release 0.1.0-test (2026122401) for x86-64 with Tor Browser 16.0.4 is signed by a trusted key and complete. Checked in 430 ms.
PASS  update asks the release page through the gateway: exit 1, mayfly: no published release was found at https://github.com/PRAVEENCHOURASIA01/mayfly/releases
PASS  a session becomes ready: with WHPX
PASS  the circuit has three relays: DE > FI > DK
PASS  the desktop is isolated: 26 probes
PASS  control, an open port is found
PASS  Mayfly and its machines open no port on this computer
PASS  leaktest passes: exit 0, 30 lines
PASS  newid replaces the desktop: Rebuilding the desktop with new circuits.
PASS  burn stops both machines: Burned in 106 ms.
PASS  the program ends: Burned. Both machines stopped in 93 ms.
PASS  a session with obfs4 bridges becomes ready: obfs4
PASS  both machines die with a killed program: after 172 ms
PASS  the next start cleans up: WARNING: The last session did not end cleanly. Its folder was removed.
PASS  no machine is left
```

## Added by the self-review

From [a later run](https://github.com/PRAVEENCHOURASIA01/mayfly/actions/runs/51650483501):

```text
Linux    PASS  the installer refuses to go back to an older signed release: exit 1, install.sh: the release on offer (1) is older than one this computer has used (2). Nothing was installed
Windows  PASS  the installer refuses to go back to an older signed release: exit 1, install.ps1: the release on offer (1) is older than one this computer has used (2). Nothing was installed
Linux    PASS  burn is as fast while the desktop floods the channel: exit 0, Burned. Both machines stopped in 40 ms., machines gone 15 ms later
Linux    PASS  a desktop that speaks for the gateway is called compromised: exit 0, Burned. Both machines stopped in 38 ms., machines gone 14 ms later
```

## Test 8 on macOS arm64

The same script passes on the development Mac in 31 seconds, with Homebrew's QEMU. That QEMU carries Apple's Hypervisor entitlement, and Gatekeeper stays on.

## What this phase found and fixed

| Found | Fixed |
| --- | --- |
| On Windows, QEMU outlived a killed `mayfly` | A job object ends both machines with the program |
| QEMU's SDL window froze on Windows | GTK is used on Linux and Windows |
| The desktop's screen changed with the size of its window, which made two people's desktops different | The desktop always uses 1440 by 900 |
| The Windows installer refused correct signatures, because PowerShell added a byte order mark | `ssh-keygen` reads the manifest from the file itself |
| Removing Mayfly on Windows changed the end of the user's PATH | The PATH is put back exactly |
| The first window on a fresh Linux machine took more than 5 seconds to open in one run, and 2.7 and 5.4 seconds in the next two | The limit is one minute. A machine that has died is still noticed at once |

## Not run

- Linux arm64: the program and images build in CI, but its runners have no KVM. No session has been run there.
- Fedora, Arch and openSUSE: the installer's package names were checked against each distribution's own package lists. The installer has only been run on Ubuntu.
- A Windows computer with a screen, and a Linux computer with one. The tests used a virtual screen.
