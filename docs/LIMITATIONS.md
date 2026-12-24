# Limitations

Mayfly reduces some risks. It does not remove them.

## Not solved

| Limitation | Why | What to do |
| --- | --- | --- |
| A compromised host sees everything | The host draws the screen and holds the memory of both machines | Use Tails from a USB drive on hardware you trust |
| No check can prove a host is clean | Good malware hides from the checks | Treat a passing `mayfly doctor` as "nothing obvious found" |
| Traffic timing can be matched | The Tor network does not defend against an observer at both ends | Avoid patterns that link you to a time and place |
| Your internet provider may see that you use Tor software | Relay addresses are public. Bridges can still be detected by traffic analysis | Use a bridge, and do not treat it as a guarantee |
| QEMU or hypervisor flaws | Mayfly depends on their isolation | Keep the host and QEMU up to date |
| Guest memory cannot be locked on macOS with QEMU's own option | macOS does not implement `mlockall`, so QEMU's `mem-lock` option fails with "Function not implemented" | macOS encrypts its swap. Mayfly must report `NOT LOCKED` there unless another method is proved |
| A compromised gateway can reach services on the host's loopback address | QEMU user-mode networking maps 10.0.2.2 to the host, and QEMU has no switch to turn that off while the internet stays reachable. The gateway's own firewall blocks it | Do not run unprotected services on the host's loopback address during a session |
| The desktop can see the host's processor type | Hardware virtualization shows the guest the host's processor features. Tor Browser hides them from websites, but hostile code that has escaped the browser could read them | Do not treat two sessions on one computer as unlinkable to code running in the desktop |
| Some programs ignore the SOCKS setting | Python's own `urllib`, for example, has no SOCKS support. Such programs get no connection, never a direct one | Use `curl`, `git`, Python's `requests` or Tor Browser |
| Swap and sleep images are not searched by the marker test | macOS lets only the administrator read them | macOS encrypts its swap. See the marker test's report for what was searched |
| No sound | Mayfly attaches no sound device, which also rules out a microphone | None |
| No independent audit | None has been done | Judge the code and tests yourself |

## Trade-offs

- **New entry relays each session.** A normal Tor client keeps the same entry relays for months, which limits how many relays can ever see its address. Mayfly forgets them so that nothing carries over between sessions. Someone who starts many sessions therefore meets more entry relays over time, and the chance that one of them is hostile grows.
- **No saved state.** Unsaved work is lost when a session ends.

This list grows as testing finds more.
