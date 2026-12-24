# Limitations

Mayfly reduces some risks. It does not remove them.

## Not solved

| Limitation | Why | What to do |
| --- | --- | --- |
| A compromised host sees everything | The host draws the screen and holds the memory of both machines | Use Tails from a USB drive on hardware you trust |
| No check can prove a host is clean | Good malware hides from the checks | Treat a passing `mayfly doctor` as "nothing obvious found" |
| Traffic timing can be matched | The Tor network does not defend against an observer at both ends | Avoid patterns that link you to a time and place |
| Your internet provider may see that you use Tor software | Relay addresses are public. Bridges can still be detected by traffic analysis | Use a bridge, and do not treat it as a guarantee |
| QEMU or hypervisor flaws | Mayfly depends on their isolation. QEMU runs with the rights of your user account, and only Linux has its system call filter | Keep the host and QEMU up to date |
| Guest memory cannot be locked on macOS | macOS has no `mlockall`, and [the other ways that were tried](DECISIONS.md#26-memory-cannot-be-locked-on-macos) failed | Mayfly shows `NOT LOCKED` there. macOS encrypts its swap |
| Sleep can write session memory to disk | On macOS, Mayfly is told before sleep and stops both machines first. On Linux and Windows it only notices after waking | Shut the session down before you close the lid. `mayfly doctor` checks disk encryption |
| `mayfly leaktest` trusts the desktop | The probes run inside it, so a desktop that has been taken over could lie | This computer also counts connections to itself. The test suite uses a separate check with full control of both machines |
| Screen capture checks are incomplete | `mayfly doctor` looks for well-known programs by name | Treat a pass as "none of the well-known programs is running" |
| A compromised gateway can reach services on the host's loopback address | QEMU user-mode networking maps 10.0.2.2 to the host, and QEMU has no switch to turn that off while the internet stays reachable. The gateway's own firewall blocks it | Do not run unprotected services on the host's loopback address during a session |
| The desktop can see the host's processor type | Hardware virtualization shows the guest the host's processor features. Tor Browser hides them from websites, but hostile code that has escaped the browser could read them | Do not treat two sessions on one computer as unlinkable to code running in the desktop |
| Programs in the desktop can find the size of its window on your screen | QEMU offers it to the desktop as a possible screen size, and has no switch to stop that. The desktop does not use it, and websites cannot see it | Leave the window at the size it opens with, or use `--full-screen` |
| Guest memory cannot be locked on Windows | QEMU offers no memory locking there | Mayfly shows `NOT LOCKED`. `mayfly doctor` checks whether the paging file is encrypted |
| Bridge lines are written to disk on Windows | QEMU can only read them from a file there. The file is removed with the session, or at the next start if Mayfly was killed | Turn on BitLocker |
| Some programs ignore the SOCKS setting | Python's own `urllib`, for example, has no SOCKS support. Such programs get no connection, never a direct one | Use `curl`, `git`, Python's `requests` or Tor Browser |
| Swap and sleep images are not searched by the marker test | macOS lets only the administrator read them | macOS encrypts its swap. See the marker test's report for what was searched |
| The first download is visible | `mayfly update` needs a gateway to download through, and the first images bring that gateway | Download them with `--direct` on a network where that is acceptable, or copy the image folder from another computer. Both are checked in the same way |
| The first install trusts the website and GitHub | The installer brings the public key with it, so someone who controls both could hand out another one. Later updates accept only the key that was installed | Compare the key in the installer with the one in the repository, from another network if you can |
| Someone can hide a newer release from you | A signed manifest proves who made a release, not that it is the newest. Mayfly refuses to go back to an older one than it has seen | Compare the version with the release page now and then |
| No sound | Mayfly attaches no sound device, which also rules out a microphone | None |
| No independent audit | None has been done | Judge the code and tests yourself |

## Trade-offs

- **New entry relays each session.** A normal Tor client keeps the same entry relays for months, which limits how many relays can ever see its address. Mayfly forgets them so that nothing carries over between sessions. Someone who starts many sessions therefore meets more entry relays over time, and the chance that one of them is hostile grows.
- **No saved state.** Unsaved work is lost when a session ends.

This list grows as testing finds more.
