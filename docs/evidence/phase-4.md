# Phase 4 evidence: commands, supervisor and guest channel

Run on 2026-12-24 on the development Mac (Apple M5, macOS 27.3, QEMU 11.2.0, HVF) with the real program and quick-compression images. The program was built with the `diagnostics` feature, which trusts a throwaway test key, hides the window and opens a root console for the test.

## Test 7: fuzzing

```text
PASS  from_guest: 6828342 inputs in 50 s, 461 edges, 1986 features
PASS  to_guest: 6263082 inputs in 50 s, 117 edges, 495 features
PASS  bridge_lines: 9119846 inputs in 50 s, 207 edges, 883 features
```

## Test 7: 50 start and stop cycles

Four sessions ran at a time. Each cycle ended in one of five ways, and the test then looked for its processes and files.

```text
PASS  Burn: 10 cycles, all machines gone at most 14 ms later
PASS  Interrupt: 10 cycles, all machines gone at most 64 ms later
PASS  Terminate: 10 cycles, all machines gone at most 78 ms later
PASS  BurnWhileStarting: 10 cycles, all machines gone at most 31 ms later
PASS  Kill: 10 cycles, all machines gone at most 565 ms later
PASS  all cycles ran: 50 in 49 s
PASS  no process is left: []
PASS  no socket or session folder is left: []
PASS  no other file is left in the data folder: []
PASS  no other file is left in the data folder: []
PASS  no other file is left in the data folder: []
PASS  no other file is left in the data folder: []
```

## Crashes and signals

```text
PASS  Ctrl+C once warns, twice burns: exit 0, Burned. Both machines stopped in 10 ms., machines gone 42 ms later
PASS  SIGTERM burns at once: exit 0, Burned. Both machines stopped in 8 ms., machines gone 65 ms later
PASS  a closed terminal burns at once: exit 0, Burned. Both machines stopped in 5 ms., machines gone 44 ms later
PASS  a gateway that dies ends the session: exit 1, ERROR: the gateway machine stopped. Both machines stopped in 4 ms., machines gone 24 ms later
PASS  a desktop that closes ends the session: exit 0, The desktop was closed, so the session is gone. Both machines stopped in 2 ms., machines gone 25 ms later
PASS  burn works when the supervisor hangs: exit 1, ERROR: the gateway machine stopped. Both machines stopped in 0 ms., machines gone 4 ms later
PASS  SIGKILL of the supervisor stops both machines: exit none, Desktop: ready 3.3 s after the start., machines gone 23 ms later
PASS  the next start removes what a killed session left: WARNING: The last session did not end cleanly. Its folder was removed.
PASS  burn works during the start: exit 0, Burned in 8 ms.
```

## Commands, including test 5 with the real program

```text
PASS  status without a session: exit 4, mayfly: no session is running
PASS  burn without a session: exit 4, mayfly: no session is running
PASS  newid without a session: exit 4, mayfly: no session is running
PASS  leaktest without a session: exit 4, mayfly: no session is running
PASS  export without a session: exit 4, mayfly: no session is running
PASS  verify accepts the images: exit 0, Release 0.1.0-test (2026122401) for arm64 with Tor Browser 16.0.4 is signed by a trusted key and complete. Checked in 204 ms.
PASS  wrong usage: exit 2, For more information, try '--help'.
PASS  a wrong bridge line is refused: exit 1, mayfly: bridge line 1 has no usable address and port
PASS  bridge remembers each choice: [("none", 0), ("obfs4", 0), ("obfs4", 0), ("custom", 1), ("none", 0)]
PASS  completions for bash: 25281 bytes
PASS  completions for zsh: 18455 bytes
PASS  completions for fish: 12134 bytes
PASS  completions for powershell: 15748 bytes
PASS  manual pages are written: exit 0, no output
PASS  every command has a page: 16 pages
PASS  test 5, up with byte 112920749 of desktop.raw changed: exit 6, ERROR: desktop.raw does not match the hash in the signed manifest. Nothing was started.
PASS  test 5, up with byte 29246215 of gateway.vmlinuz changed: exit 6, ERROR: gateway.vmlinuz does not match the hash in the signed manifest. Nothing was started.
PASS  test 5, up with byte 1330 of manifest.json changed: exit 6, ERROR: the manifest was not signed by a key this build trusts. Nothing was started.
PASS  test 5, up with an older release: exit 6, ERROR: release 2026122401 is older than release 2026122402, which this computer has already accepted. Nothing was started.
PASS  test 5, the explicit override works: Gateway: started with HVF.
PASS  the desktop starts: Desktop: ready 3.2 s after the start.
PASS  the session is ready: Ready. Everything in this desktop is lost when it closes.
PASS  a second session is refused: exit 5, mayfly: a session is already running
PASS  status shows a complete session: 3 relays, {"reason":"QEMU cannot lock memory on macOS, which encrypts its swap","state":"not_locked"}
PASS  leaktest passes: exit 0, The probes run inside the desktop, so a desktop that has been taken over could lie about them. This computer counts connections to itself on its own.
PASS  leaktest prints its evidence: 28 lines
PASS  export writes an encrypted file: exit 0, Exported 20.0 MB to ~/Projects/mayfly/out/sessions/lane-1/work/report.bin.age, encrypted with age.
PASS  the age program restores the same bytes: 20000000 bytes, 2031 ms to export
PASS  export never overwrites a file: exit 1, mayfly: ~/Projects/mayfly/out/sessions/lane-1/work/report.bin.age already exists
PASS  export of missing is refused: exit 1, mayfly: the desktop has no such file
PASS  export of folder is refused: exit 1, mayfly: that path is not a regular file
PASS  export of pipe is refused: exit 1, mayfly: that path is not a regular file
PASS  export of /dev/zero is refused: exit 1, mayfly: that path is not a regular file
PASS  refused exports leave no file: []
PASS  newid rebuilds the desktop: exit 0, Rebuilding the desktop with new circuits.
PASS  only the desktop machine was replaced: [(65535, Desktop), (65534, Gateway)] became [(65603, Desktop), (65534, Gateway)] in 6213 ms
PASS  the old desktop's files are gone: ["0", "status 1"]
PASS  the circuits are new: DE > DE > AT
PASS  leaktest notices a gateway without its firewall: exit 7, The probes run inside the desktop, so a desktop that has been taken over could lie about them. This computer counts connections to itself on its own.
PASS  a leak ends the session: exit 7, ERROR: The isolation check found a path around the Tor network. The session was stopped. Both machines stopped in 21 ms.
PASS  no machine is left: 
PASS  uninstall waits for the session to end: exit 5, mayfly: a session is already running
PASS  uninstall --dry-run removes nothing: exit 0, QEMU stays installed, because other programs may use it.
PASS  uninstall asks first: exit 1, Remove them? [y/N] mayfly: nothing was removed
PASS  uninstall keeps only files it did not create: ["note.txt"] left
```

## Test 4 with the real program

```text
PASS  killed: no machine is left (exit none, Isolation: passed, 26 probes in 3218 ms.)
PASS  burn: no machine is left (exit 0, Burned. Both machines stopped in 9 ms.)
PASS  crash: no machine is left (exit none, Tor: 45% Asking for relay descriptors)
PASS  normal: no machine is left (exit 0, The desktop was closed, so the session is gone. Both machines stopped in 4 ms.)
PASS  control, the search finds a marker left on purpose, in two encodings
SEARCHED  ~/Projects/mayfly/out/marker/home-normal: 9 files, 851587722 bytes, 0 files older than the test skipped
SEARCHED  ~/Projects/mayfly/out/marker/home-burn: 9 files, 851587722 bytes, 0 files older than the test skipped
SEARCHED  ~/Projects/mayfly/out/marker/home-crash: 10 files, 851587826 bytes, 0 files older than the test skipped
SEARCHED  ~/Projects/mayfly/out/marker/home-killed: 10 files, 851587826 bytes, 0 files older than the test skipped
SEARCHED  ~/Projects/mayfly/out/images: 13 files, 851667719 bytes, 0 files older than the test skipped
ABSENT  ~/Projects/mayfly/out/signed
ABSENT  ~/Library/Application Support/mayfly
ABSENT  ~/.local/share/mayfly
ABSENT  ~/.local/state/mayfly
SEARCHED  $TMPDIR: 0 files, 0 bytes, 12372 files older than the test skipped
SEARCHED  /tmp: 1 files, 5679 bytes, 173670 files older than the test skipped
SEARCHED  /var/tmp: 0 files, 0 bytes, 0 files older than the test skipped
SEARCHED  /var/log: 4 files, 20717868 bytes, 70 files older than the test skipped
SEARCHED  ~/Library/Logs: 2 files, 2524319 bytes, 162 files older than the test skipped
ABSENT  ~/Library/Saved Application State
SEARCHED  /Library/Logs: 0 files, 0 bytes, 159 files older than the test skipped
ABSENT OR HIDDEN  /private/var/vm/swapfile0
NOT SEARCHED  /private/var/vm/sleepimage
SEARCHED  system log, last 4 minutes, 6943864 bytes
NOT SEARCHED  58 paths that this user may not read, listed in out/marker/not-readable.txt
PASS  test 4, 4 markers are in none of the 58 files searched
```

## Built-in bridges

```text
PASS  obfs4: ready after 27 s
PASS  snowflake: ready after 45 s
PASS  meek: ready after 101 s
```
