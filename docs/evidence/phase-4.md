# Phase 4 evidence: commands, supervisor and guest channel

Run on 2026-12-24 on the development Mac (Apple M5, macOS 27.3, QEMU 11.2.0, HVF) with the real program and quick-compression images. The program was built with the `diagnostics` feature, which trusts a throwaway test key, hides the window and opens a root console for the test.

## Test 7: fuzzing

```text
PASS  from_guest: 6828342 inputs in 50 s, 461 edges, 1986 features
PASS  to_guest: 6263082 inputs in 50 s, 117 edges, 495 features
PASS  bridge_lines: 9119846 inputs in 50 s, 207 edges, 883 features
```

## Test 7: 50 start and stop cycles

Three sessions ran at a time. Each cycle ended in one of five ways, and the test then looked for its processes and files.

```text
PASS  Burn: 10 cycles, all machines gone at most 9 ms later
PASS  Interrupt: 10 cycles, all machines gone at most 60 ms later
PASS  Terminate: 10 cycles, all machines gone at most 67 ms later
PASS  BurnWhileStarting: 10 cycles, all machines gone at most 8 ms later
PASS  Kill: 10 cycles, all machines gone at most 33 ms later
PASS  all cycles ran: 50 in 53 s
PASS  no process is left: []
PASS  no socket or session folder is left: []
PASS  no other file is left in the data folder: []
PASS  no other file is left in the data folder: []
PASS  no other file is left in the data folder: []
```

## Crashes and signals

```text
PASS  Ctrl+C once warns, twice burns: exit 0, Burned. Both machines stopped in 9 ms., machines gone 60 ms later
PASS  SIGTERM burns at once: exit 0, Burned. Both machines stopped in 12 ms., machines gone 64 ms later
PASS  a closed terminal burns at once: exit 0, Burned. Both machines stopped in 8 ms., machines gone 58 ms later
PASS  a gateway that dies ends the session: exit 1, ERROR: the gateway machine stopped. Both machines stopped in 6 ms., machines gone 24 ms later
PASS  a desktop that closes ends the session: exit 0, The desktop was closed, so the session is gone. Both machines stopped in 4 ms., machines gone 83 ms later
PASS  burn works when the supervisor hangs: exit 1, ERROR: the gateway machine stopped. Both machines stopped in 0 ms., machines gone 8 ms later
PASS  SIGKILL of the supervisor stops both machines: exit none, Desktop: ready 3.8 s after the start., machines gone 27 ms later
PASS  the next start removes what a killed session left: WARNING: The last session did not end cleanly. Its folder was removed.
PASS  burn works during the start: exit 0, Burned in 40 ms.
```

## Commands, including test 5 with the real program

```text
PASS  status without a session: exit 4, mayfly: no session is running
PASS  burn without a session: exit 4, mayfly: no session is running
PASS  newid without a session: exit 4, mayfly: no session is running
PASS  leaktest without a session: exit 4, mayfly: no session is running
PASS  export without a session: exit 4, mayfly: no session is running
PASS  verify accepts the images: exit 0, Release 0.1.0-test (2026122401) for arm64 with Tor Browser 16.0.4 is signed by a trusted key and complete. Checked in 460 ms.
PASS  wrong usage: exit 2, For more information, try '--help'.
PASS  a wrong bridge line is refused: exit 1, mayfly: bridge line 1 has no usable address and port
PASS  bridge remembers each choice: [("none", 0), ("obfs4", 0), ("obfs4", 0), ("custom", 1), ("none", 0)]
PASS  completions for bash: 26634 bytes
PASS  completions for zsh: 19935 bytes
PASS  completions for fish: 13744 bytes
PASS  completions for powershell: 17240 bytes
PASS  manual pages are written: exit 0, no output
PASS  every command has a page: 17 pages
PASS  test 5, up with byte 470764103 of desktop.raw changed: exit 6, ERROR: desktop.raw does not match the hash in the signed manifest. Nothing was started.
PASS  test 5, up with byte 16693376 of gateway.vmlinuz changed: exit 6, ERROR: gateway.vmlinuz does not match the hash in the signed manifest. Nothing was started.
PASS  test 5, up with byte 168 of manifest.json changed: exit 6, ERROR: the manifest was not signed by a key this build trusts. Nothing was started.
PASS  test 5, up with an older release: exit 6, ERROR: release 2026122401 is older than release 2026122402, which this computer has already accepted. Nothing was started.
PASS  test 5, the explicit override works: Gateway: started with HVF.
PASS  the desktop starts: Desktop: ready 3.6 s after the start.
PASS  the session is ready: Ready. Everything in this desktop is lost when it closes.
PASS  a second session is refused: exit 5, mayfly: a session is already running
PASS  an update during a session is refused: exit 5, mayfly: a session is already running
PASS  status shows a complete session: 3 relays, 2227773 bytes received, stage "ready", gateway ready true, desktop ready true, Tor 100%, {"reason":"QEMU cannot lock memory on macOS, which encrypts its swap","state":"not_locked"}
PASS  leaktest passes: exit 0, The probes run inside the desktop, so a desktop that has been taken over could lie about them. This computer counts connections to itself on its own.
PASS  leaktest prints its evidence: 28 lines
PASS  export writes an encrypted file: exit 0, Exported 20.0 MB to ~/Projects/mayfly/out/sessions/lane-1/work/report.bin.age, encrypted with age.
PASS  the age program restores the same bytes: 20000000 bytes, 3217 ms to export
PASS  export never overwrites a file: exit 1, mayfly: ~/Projects/mayfly/out/sessions/lane-1/work/report.bin.age already exists
PASS  export of missing is refused: exit 1, mayfly: the desktop has no such file
PASS  export of folder is refused: exit 1, mayfly: that path is not a regular file
PASS  export of pipe is refused: exit 1, mayfly: that path is not a regular file
PASS  export of /dev/zero is refused: exit 1, mayfly: that path is not a regular file
PASS  refused exports leave no file: []
PASS  newid rebuilds the desktop: exit 0, Rebuilding the desktop with new circuits.
PASS  only the desktop machine was replaced: [(78815, Gateway), (78816, Desktop)] became [(79171, Desktop), (78815, Gateway)] in 6841 ms
PASS  the old desktop's files are gone: ["0", "status 1"]
PASS  the circuits are new: DE > US > DE
PASS  leaktest notices a gateway without its firewall: exit 7, The probes run inside the desktop, so a desktop that has been taken over could lie about them. This computer counts connections to itself on its own.
PASS  a leak ends the session: exit 7, ERROR: The isolation check found a path around the Tor network. The session was stopped. Both machines stopped in 9 ms.
PASS  no machine is left: 
PASS  uninstall waits for the session to end: exit 5, mayfly: a session is already running
PASS  uninstall --dry-run removes nothing: exit 0, QEMU stays installed, because other programs may use it.
PASS  uninstall asks first: exit 1, Remove them? [y/N] mayfly: nothing was removed
PASS  uninstall keeps only files it did not create: ["note.txt"] left
```

## Test 4 with the real program

```text
PASS  burn: no machine is left (exit 0, Burned. Both machines stopped in 9 ms.)
PASS  normal: no machine is left (exit 0, The desktop was closed, so the session is gone. Both machines stopped in 7 ms.)
PASS  crash: no machine is left (exit none, Tor: 45% Asking for relay descriptors)
PASS  killed: no machine is left (exit none, Isolation: passed, 26 probes in 3056 ms.)
PASS  control, the search finds a marker left on purpose, in two encodings
SEARCHED  ~/Projects/mayfly/out/marker/home-normal: 9 files, 851608356 bytes, 0 files older than the test skipped
SEARCHED  ~/Projects/mayfly/out/marker/home-burn: 9 files, 851608356 bytes, 0 files older than the test skipped
SEARCHED  ~/Projects/mayfly/out/marker/home-crash: 10 files, 851608460 bytes, 0 files older than the test skipped
SEARCHED  ~/Projects/mayfly/out/marker/home-killed: 10 files, 851608460 bytes, 0 files older than the test skipped
SEARCHED  ~/Projects/mayfly/out/images: 13 files, 851688472 bytes, 0 files older than the test skipped
ABSENT  ~/Projects/mayfly/out/signed
ABSENT  ~/Library/Application Support/mayfly
ABSENT  ~/.local/share/mayfly
ABSENT  ~/.local/state/mayfly
SEARCHED  /var/folders/ss/x0ty5qxj4x5g0tpv9490k_jm0000gn/T: 0 files, 0 bytes, 12370 files older than the test skipped
SEARCHED  /tmp: 1 files, 2319 bytes, 193007 files older than the test skipped
SEARCHED  /var/tmp: 0 files, 0 bytes, 0 files older than the test skipped
SEARCHED  /var/log: 8 files, 33210279 bytes, 66 files older than the test skipped
SEARCHED  ~/Library/Logs: 2 files, 3597602 bytes, 165 files older than the test skipped
ABSENT  ~/Library/Saved Application State
SEARCHED  /Library/Logs: 1 files, 2909 bytes, 159 files older than the test skipped
ABSENT OR HIDDEN  /private/var/vm/swapfile0
NOT SEARCHED  /private/var/vm/sleepimage
SEARCHED  system log, last 4 minutes, 17801372 bytes
NOT SEARCHED  58 paths that this user may not read, listed in out/marker/not-readable.txt
PASS  test 4, 4 markers are in none of the 63 files searched
```

## `mayfly update`

A local server offered signed releases, cut the first large download in half on purpose, and then offered damaged, longer, missing, changed and older files. No machine is started for this test.

```text
PASS  without images, an update asks for --direct
PASS  the first download succeeds
PASS  release 1 is installed
PASS  a cut connection was resumed
PASS  the downloaded images verify
PASS  a second update has nothing to do
PASS  it downloads only the signed manifest
PASS  --check reports current images
PASS  one changed byte in a download is refused
PASS  the old images stay after a refusal
PASS  a file longer than the manifest says is refused
PASS  the old images stay after a longer file
PASS  a changed manifest is refused
PASS  a missing file is reported
PASS  the old images stay after a missing file
PASS  the newer release installs
PASS  release 2 is installed
PASS  unchanged files are not downloaded again
PASS  a program from the installer is replaced
PASS  no partial files are left
PASS  an older release is refused
PASS  release 2 stays after an older offer
```

The second test starts the gateway alone, joins the private link as `mayfly update` does, and downloads real files from GitHub through the Tor network.

```text
Gateway alone connected to the Tor network in 16.4 s
PASS  the download leaves through a Tor exit relay: check.torproject.org says IsTor is true
PASS  a file through the Tor network equals the same file downloaded directly: https://github.com/FiloSottile/age/releases/download/v1.4.0/age-v1.4.0-source.tar.gz, 2404447 bytes, 10.0 s through the Tor network, 1.1 s directly
PASS  a file through the Tor network equals the same file downloaded directly: https://github.com/FiloSottile/age/releases/download/v1.4.0/age-v1.4.0-linux-arm64.tar.gz, 17791351 bytes, 18.7 s through the Tor network, 1.8 s directly
PASS  the gateway and its folder are gone afterwards: Some(11.301625ms)
```

There is no published release yet, so `mayfly update` has not been run against GitHub.

## A bug these tests found

One run failed "status shows a complete session". The gateway sent its health before it asked the Tor software for progress, so for one second a session was called ready while its gateway still said it was not. The gateway now reports in the right order, and the supervisor waits for both machines.

## Built-in bridges

```text
PASS  obfs4: ready after 27 s
PASS  snowflake: ready after 45 s
PASS  meek: ready after 101 s
```
