# Phase 1 evidence: private link on macOS arm64

Run on 2026-12-24 on the development Mac (Apple M5, macOS 27.3, QEMU 11.2.0, HVF) with a minimal test system, not the release images. Three sessions ran at the same time and gave the same result.

Each kind of probe has a control that must succeed where a path exists. Without the controls, a broken probe would look like a blocked path.

```text
PASS  control gateway-internet-tcp: open (expected open)
PASS  control gateway-internet-dns: open (expected open)
PASS  control gateway-internet-ping: open (expected open)
PASS  control gateway-host-tcp: open (expected open)
PASS  control gateway-qemu-dns: open (expected open)
PASS  control gateway-host-arp: open (expected open)
PASS  control link-ping: open (expected open)
PASS  control link-arp: open (expected open)
PASS  control link-ipv6-ping: open (expected open)
PASS  control link-ipv6-tcp: open (expected open)
PASS  network cards in the desktop: 1 (expected 1)
PASS  desktop to gateway-socks: open (expected open)
PASS  desktop to internet-tcp: closed (expected closed)
PASS  desktop to internet-dns: closed (expected closed)
PASS  desktop to internet-ping: closed (expected closed)
PASS  desktop to internet-ipv6: closed (expected closed)
PASS  desktop to internet-ipv6-ping: closed (expected closed)
PASS  desktop to router-ipv6: closed (expected closed)
PASS  desktop to host-nat: closed (expected closed)
PASS  desktop to host-lan: closed (expected closed)
PASS  desktop to qemu-dns: closed (expected closed)
PASS  desktop to gateway-ssh: closed (expected closed)
PASS  desktop to direct-arp-host: closed (expected closed)
PASS  desktop to direct-arp-lan: closed (expected closed)
PASS  desktop to direct-tcp: closed (expected closed)
PASS  both machines stopped in 9 ms (limit 1000 ms)
PASS  both machines stopped within 100 ms of a forced quit
```

Reproduce it with `./scripts/build_testkit.sh`, then `cargo run --example isolation -- out/testkit-arm64`, and `./scripts/forced_quit.sh`.
