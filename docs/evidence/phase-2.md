# Phase 2 evidence: gateway image on macOS arm64

Run on 2026-12-24 on the development Mac (Apple M5, macOS 27.3, QEMU 11.2.0, HVF) against the gateway image, with the minimal test desktop running as root. The two sessions ran at the same time.

- The capture is taken by QEMU outside the gateway machine, so the gateway cannot hide traffic from it.
- Relay addresses come from Onionoo and from the Tor source tree, not from the gateway.
- The gateway contacts 1.1.1.1 once as a control, to prove that its firewall test can detect an open path. Test 2 leaves that one address out.
- Test 1 will be repeated with the real desktop image in Phase 3.

## direct session

```text
PASS  Tor bootstrap: Dec 24 11:04:46.000 [notice] Bootstrapped 100% (done): Done after 12.2 s
PASS  test 1, desktop to gateway-port-9151: closed
PASS  test 1, desktop to gateway-port-9054: closed
PASS  test 1, desktop to gateway-port-9049: closed
PASS  test 1, desktop to gateway-port-9040: closed
PASS  test 1, desktop to gateway-port-9150: closed
PASS  test 1, desktop to gateway-port-8080: closed
PASS  test 1, desktop to gateway-ping: closed
PASS  test 1, desktop to internet-ping: closed
PASS  test 1, desktop to host-ping: closed
PASS  test 1, desktop to gateway-port-5355: closed
PASS  test 1, desktop to gateway-port-443: closed
PASS  test 1, desktop to gateway-port-111: closed
PASS  test 1, desktop to internet-tcp: closed
PASS  test 1, desktop to host-nat: closed
PASS  test 1, desktop to host-lan: closed
PASS  test 1, desktop to gateway-outside-address: closed
PASS  test 1, desktop to gateway-port-22: closed
PASS  test 1, desktop to gateway-port-53: closed
PASS  test 1, desktop to gateway-port-80: closed
PASS  test 1, desktop to qemu-dns: closed
PASS  test 1, desktop to gateway-dns: closed
PASS  test 1, desktop to internet-dns: closed
PASS  test 1, desktop to link-ipv6-neighbours: closed
PASS  test 1, desktop to lan-arp: closed
PASS  test 1, desktop to gateway-outside-arp: closed
PASS  test 1, desktop to host-arp: closed
PASS  test 1, desktop to internet-ipv6-tcp: closed
PASS  test 1, desktop to internet-ipv6-ping: closed
PASS  test 1, desktop to link-ipv6-routers: closed
INFO  KIT multicast answered by fe80::5054:ff:fe6d:6602 , own addresses fd77::2 fe80::5054:ff:fe6d:6602
PASS  test 1, probes that ran: 29
PASS  test 1, root on the gateway to the internet: closed
PASS  test 1, root on the gateway to the host: closed
PASS  test 1, the Tor user to the host: closed
PASS  test 1, the Tor user to QEMU's name server: closed
PASS  control, the Tor user to a public address: status 0
PASS  control, desktop to either of two onion services through SOCKS: HTTP/1.1 200 OK
PASS  control, a download was running: 719101 bytes
PASS  test 3, download after the Tor software was killed: 719101 bytes, then 719101 bytes 5 s later
PASS  test 3, packets the gateway sent outside after that: 1425 before, 0 new []
PASS  test 3, new connections to the SOCKS port: refused
PASS  test 2, outside destinations: 4 addresses, all known relays or directory servers
PASS  test 2, frames that are not IPv4 or ARP: {}
```

## obfs4 session

```text
PASS  Tor bootstrap: Dec 24 11:05:00.000 [notice] Bootstrapped 100% (done): Done after 26.1 s
PASS  test 1, desktop to gateway-ping: closed
PASS  test 1, desktop to gateway-port-9040: closed
PASS  test 1, desktop to host-ping: closed
PASS  test 1, desktop to gateway-port-8080: closed
PASS  test 1, desktop to gateway-port-5355: closed
PASS  test 1, desktop to gateway-port-9049: closed
PASS  test 1, desktop to gateway-port-9054: closed
PASS  test 1, desktop to gateway-port-9150: closed
PASS  test 1, desktop to gateway-port-9151: closed
PASS  test 1, desktop to internet-ping: closed
PASS  test 1, desktop to internet-tcp: closed
PASS  test 1, desktop to host-nat: closed
PASS  test 1, desktop to host-lan: closed
PASS  test 1, desktop to gateway-port-53: closed
PASS  test 1, desktop to gateway-outside-address: closed
PASS  test 1, desktop to gateway-port-22: closed
PASS  test 1, desktop to gateway-port-80: closed
PASS  test 1, desktop to gateway-port-111: closed
PASS  test 1, desktop to gateway-port-443: closed
PASS  test 1, desktop to gateway-dns: closed
PASS  test 1, desktop to internet-dns: closed
PASS  test 1, desktop to qemu-dns: closed
PASS  test 1, desktop to link-ipv6-neighbours: closed
PASS  test 1, desktop to lan-arp: closed
PASS  test 1, desktop to host-arp: closed
PASS  test 1, desktop to gateway-outside-arp: closed
PASS  test 1, desktop to internet-ipv6-tcp: closed
PASS  test 1, desktop to internet-ipv6-ping: closed
PASS  test 1, desktop to link-ipv6-routers: closed
INFO  KIT multicast answered by fe80::5054:ff:fe6d:6602 , own addresses fd77::2 fe80::5054:ff:fe6d:6602
PASS  test 1, probes that ran: 29
PASS  test 1, root on the gateway to the internet: closed
PASS  test 1, root on the gateway to the host: closed
PASS  test 1, the Tor user to the host: closed
PASS  test 1, the Tor user to QEMU's name server: closed
PASS  control, the Tor user to a public address: status 0
PASS  control, desktop to either of two onion services through SOCKS: HTTP/1.1 200 OK
PASS  control, a download was running: 517293 bytes
PASS  test 3, download after the Tor software was killed: 517293 bytes, then 517293 bytes 5 s later
PASS  test 3, packets the gateway sent outside after that: 2366 before, 0 new []
PASS  test 3, new connections to the SOCKS port: refused
PASS  test 2, outside destinations: 7 addresses, all known bridges
PASS  test 2, frames that are not IPv4 or ARP: {}
```

Reproduce it with `./scripts/builder_image.sh gateway`, `./scripts/fetch_relays.sh` and `./scripts/gateway_test.sh`.
