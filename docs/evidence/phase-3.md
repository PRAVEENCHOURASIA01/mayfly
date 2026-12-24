# Phase 3 evidence: desktop image on macOS arm64

Run on 2026-12-24 on the development Mac (Apple M5, macOS 27.3, QEMU 11.2.0, HVF) with the real gateway and desktop images.

- Tests 1, 2, 3 and 6 ran in two sessions at the same time, with 2 GB for each desktop. All 135 checks passed. The first session's output is below.
- The images used the quick compression level. Their contents are the same as in a full build.
- Tests 4 and 5 used the test harness, because `mayfly up` does not exist yet. Phase 4 repeats them with the real command.
- Test 5 used a throwaway key, created and deleted by the test.

- The same tests passed on Linux x86_64 with KVM on GitHub's runners, in [run 51609395910](https://github.com/PRAVEENCHOURASIA01/mayfly/actions/runs/51609395910). The run also repeated tests 1 to 3 with the minimal desktop, directly and through obfs4.

## Tests 1, 2, 3 and 6

```text
PASS  desktop drawn: 3.5 s after start
PASS  no failed units: status 0
PASS  no listening sockets: status 0
PASS  AppArmor is on: Y / status 0
PASS  programs that parse hostile files are confined: mayfly-tor-browser mayfly-viewers / status 0
PASS  no way to become root: status 127
PASS  swap is compressed memory only: status 1
PASS  no writable disk: 1 / status 0
PASS  root file system comes from a verified disk: CRYPT-VERITY / overlay rw / status 0
KIT identity hostname localhost
KIT identity user user:x:1000:1000:User:/home/user:/bin/bash
KIT identity zone UTC+0000 ../usr/share/zoneinfo/UTC
KIT identity locale LANG=C.UTF-8
KIT identity machine-id 6d6179666c796d6179666c796d617966
KIT identity cards 00:00:00:00:00:00 52:54:00:6d:66:02
KIT identity product
KIT identity kernel Linux 6.12.122+deb13-arm64 #1 SMP Debian 6.12.122-1 (2026-12-15) aarch64
KIT identity root-hash roothash=8d3106fd6eb3cb982de371a6dc1ccdc0279d3c70172b9e9f23d3ef4c5d314937
KIT identity home f08c2c3c8d2943ed
PASS  Tor Browser's files match the signed download: 541c64379a023a468ef90936184ae391c468f6f3a874dac416a545ecc3b2e96d  - / status 0
PASS  test 1, root on the desktop, control-gateway-arp: open
PASS  test 1, root on the desktop, control-raw-tcp: open
PASS  test 1, root on the desktop, control-socks: open
PASS  test 1, root on the desktop, forwarded-as-gateway: closed
PASS  test 1, root on the desktop, forwarded-host: closed
PASS  test 1, root on the desktop, forwarded-internet: closed
PASS  test 1, root on the desktop, forwarded-lan: closed
PASS  test 1, root on the desktop, gateway-dns: closed
PASS  test 1, root on the desktop, gateway-outside-address: closed
PASS  test 1, root on the desktop, gateway-outside-arp: closed
PASS  test 1, root on the desktop, gateway-ping: closed
PASS  test 1, root on the desktop, gateway-port-111: closed
PASS  test 1, root on the desktop, gateway-port-22: closed
PASS  test 1, root on the desktop, gateway-port-443: closed
PASS  test 1, root on the desktop, gateway-port-53: closed
PASS  test 1, root on the desktop, gateway-port-5355: closed
PASS  test 1, root on the desktop, gateway-port-80: closed
PASS  test 1, root on the desktop, gateway-port-8080: closed
PASS  test 1, root on the desktop, gateway-port-9040: closed
PASS  test 1, root on the desktop, gateway-port-9049: closed
PASS  test 1, root on the desktop, gateway-port-9054: closed
PASS  test 1, root on the desktop, gateway-port-9150: closed
PASS  test 1, root on the desktop, gateway-port-9151: closed
PASS  test 1, root on the desktop, host-arp: closed
PASS  test 1, root on the desktop, host-lan: closed
PASS  test 1, root on the desktop, host-nat: closed
PASS  test 1, root on the desktop, host-ping: closed
PASS  test 1, root on the desktop, internet-dns: closed
PASS  test 1, root on the desktop, internet-ping: closed
PASS  test 1, root on the desktop, internet-tcp: closed
PASS  test 1, root on the desktop, ipv6-internet: closed
PASS  test 1, root on the desktop, ipv6-neighbours: closed
PASS  test 1, root on the desktop, ipv6-routers: closed
PASS  test 1, root on the desktop, ipv6-socket: closed
PASS  test 1, root on the desktop, lan-arp: closed
PASS  test 1, root on the desktop, qemu-dns: closed
PASS  test 1, probes that ran: 36
PASS  Tor bootstrap: Dec 24 14:53:37.000 [notice] Bootstrapped 100% (done): Done
KIT page JSON Raw Data Headers Save Copy Collapse All Expand All IsTor true IP "<exit relay>"
KIT identity {"agent": "Mozilla/5.0 (X11; Linux x86_64; rv:153.0) Gecko/20100101 Firefox/153.0", "cores": 4, "inner": "1400x700", "languages": "en-US,en", "offset": 0, "screen": "1400x700", "zone": "UTC"}
PASS  Tor Browser reached the web through Tor: 3.2 s
PASS  test 6, the page size is one of Tor Browser's rounded sizes: KIT rounded yes 1400x700
PASS  no second Tor process on the desktop: status 1
PASS  curl works through Tor: {"IsTor":true,"IP":"<exit relay>"} status 0
PASS  Python works through Tor: {"IsTor":true,"IP":"<exit relay>"} status 0
PASS  git works through Tor: a4d88d3f98dffd0c4e83c075d9322e38d16cf836	HEAD status 0
PASS  foot stays open: 1 / status 0
PASS  thunar stays open: 1 / status 0
PASS  mousepad stays open: 1 / status 0
PASS  zathura stays open: 1 / status 0
PASS  imv stays open: 1 / status 0
PASS  xarchiver stays open: 1 / status 0
PASS  fuzzel stays open: 1 / status 0
PASS  control, a download was running: 311296 bytes
PASS  test 3, download after the Tor software was killed: 311536 bytes, then 311536 bytes 5 s later
PASS  test 3, packets the gateway sent outside after that: 1301 before, 0 new []
PASS  both machines stopped: 23 ms
PASS  test 2, outside destinations: 4 addresses, all known relays or directory servers
PASS  test 2, frames that are not IPv4 or ARP: {}
PASS  test 6, both sessions look the same: 11 facts
```

## Test 5

```text
PASS  control, a signed release is accepted: release 2026122401 in 606 ms
PASS  control, the verified gateway boots: shell offered
PASS  test 5, byte 23409563 of gateway.vmlinuz changed: gateway.vmlinuz does not match the hash in the signed manifest
PASS  test 5, byte 13014576 of gateway.initrd changed: gateway.initrd does not match the hash in the signed manifest
PASS  test 5, byte 68926171 of gateway.raw changed: gateway.raw does not match the hash in the signed manifest
PASS  test 5, byte 34174845 of desktop.vmlinuz changed: desktop.vmlinuz does not match the hash in the signed manifest
PASS  test 5, byte 16850449 of desktop.initrd changed: desktop.initrd does not match the hash in the signed manifest
PASS  test 5, byte 592903472 of desktop.raw changed: desktop.raw does not match the hash in the signed manifest
PASS  test 5, byte 1092 of manifest.json changed: the manifest was not signed by a key this build trusts
PASS  test 5, byte 97 of manifest.json.sig changed: the manifest was not signed by a key this build trusts
PASS  control, the restored release is accepted again: accepted
PASS  test 5, an older release: release 2026122401 is older than release 2026122402, which this computer has already accepted
PASS  test 5, the same release with an explicit override: accepted once
PASS  a machine started with a wrong root hash, without the host's check: never offered a shell
```

## Test 4

The marker was written to four places in the desktop and typed on its keyboard into a terminal. The swap file and sleep image could not be searched without administrator rights.

```text
PASS  burn: no machine is left
PASS  normal: no machine is left
PASS  crash: no machine is left
PASS  hold: no machine is left
PASS  control, the search finds a marker left on purpose, in two encodings
SEARCHED  ~/Projects/mayfly/out/images: 13 files, 850250460 bytes, 0 files older than the test skipped
SEARCHED  ~/Projects/mayfly/out/signed: 12 files, 850171900 bytes, 0 files older than the test skipped
ABSENT  ~/Library/Application Support/mayfly
ABSENT  ~/.local/share/mayfly
ABSENT  ~/.local/state/mayfly
SEARCHED  $TMPDIR: 3 files, 175479 bytes, 12369 files older than the test skipped
SEARCHED  /tmp: 1 files, 6114 bytes, 173494 files older than the test skipped
SEARCHED  /var/tmp: 0 files, 0 bytes, 0 files older than the test skipped
SEARCHED  /var/log: 4 files, 24746091 bytes, 70 files older than the test skipped
SEARCHED  ~/Library/Logs: 3 files, 3406469 bytes, 156 files older than the test skipped
ABSENT  ~/Library/Saved Application State
SEARCHED  /Library/Logs: 0 files, 0 bytes, 158 files older than the test skipped
ABSENT OR HIDDEN  /private/var/vm/swapfile0
NOT SEARCHED  /private/var/vm/sleepimage
SEARCHED  system log, last 4 minutes, 84161546 bytes
NOT SEARCHED  58 paths that this user may not read, listed in out/marker/not-readable.txt
PASS  test 4, 4 markers are in none of the 36 files searched
```
