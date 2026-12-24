# Threat model

This document says what Mayfly tries to protect, from whom, and where that protection ends.

## What Mayfly protects

1. **Network location.** Programs in the desktop must not reveal the host's IP address to the sites they contact.
2. **Session contents.** Files, history and memory from a session should not remain on the host disk after it ends.
3. **Session separation.** Two sessions should not be linkable through identifiers that Mayfly creates.
4. **The host.** Code that runs in the desktop should not reach the host's files, network or devices.

## Who it defends against

| Adversary | Can do | Mayfly's answer |
| --- | --- | --- |
| A website or exit relay | See traffic that leaves the Tor network, serve hostile pages | Unmodified Tor Browser, identical system settings for every user, separate circuits |
| Hostile code in the desktop, including root | Send any packet, read anything in the desktop | The desktop's only network card reaches only the gateway's SOCKS ports |
| A local network observer or internet provider | See connections leave the host | All traffic goes to Tor relays or bridges. Bridges make Tor use harder to detect, not impossible |
| Someone who gets the powered-off computer later | Read the host disk | Mayfly writes no session data to disk. Host swap and sleep images remain a risk |
| A tampered download | Replace images or the program | Signed manifest checked before boot, with older versions refused |

## Who it does not defend against

- **Someone who controls the host.** Malware, a keylogger, a screen recorder or an employer's monitoring agent on the host sees everything in the session.
- **Someone who can watch both ends of a circuit.** An observer at your connection and at the destination can match timing and volume.
- **Someone with a hypervisor exploit.** A flaw in QEMU, HVF, KVM or WHPX could let desktop code reach the host.
- **Someone with physical access to the running computer.** Session memory is readable by the host.
- **You identifying yourself.** Signing in to an account, reusing a name or uploading a file with metadata links the session to you.

## Trust boundaries

```
 internet ── gateway VM ── private link ── desktop VM
                 │                             │
                 └──────── virtio-serial ──────┘
                               │
                          host program ── host system
```

| Boundary | Trusted side | Rule |
| --- | --- | --- |
| Desktop to gateway | Gateway | Only SOCKS ports accept traffic. Everything else is dropped, never forwarded |
| Gateway to internet | Gateway | Only the Tor user may send. Private ranges are blocked, except what user-mode networking needs |
| Any guest to host program | Host program | Every byte is hostile. Messages are versioned and length-limited, and the parser is fuzzed |
| Images to host program | Host program | Nothing boots until its signature, hash and version are checked |
| Download to installer | Installer | Nothing runs until its signature and checksum are checked |

The gateway is trusted more than the desktop and less than the host. If the gateway is compromised, the attacker learns the host's IP address and can see which circuits the session uses.

## Assumptions

- The host system, its firmware and its hypervisor work as documented.
- The release signing key has not been stolen.
- Debian packages, the Tor software and Tor Browser are what their projects published.

## How these claims are tested

The tests in [TESTING.md](TESTING.md) try to break each claim. A claim without a passing test on a platform is not made for that platform.
