# Architecture

## Two machines per session

| | Gateway | Desktop |
| --- | --- | --- |
| Purpose | Tor software, nftables firewall | Programs the user runs |
| Memory | 512 MB | 4 GB, or 2 GB with `--lite` |
| Network | QEMU user-mode networking, and the private link | The private link only |
| Root disk | Read-only, dm-verity | Read-only, dm-verity |
| Writes | Size-limited overlay in memory | Size-limited overlay in memory |

## Host program

One Rust binary, `mayfly`, holds the command line, the terminal interface and the supervisor. It runs without root or administrator rights.

VM control sits behind a `Hypervisor` trait with one backend, QEMU:

| Host | Accelerator |
| --- | --- |
| macOS | HVF |
| Linux | KVM |
| Windows | WHPX |

If the accelerator is missing, Mayfly refuses to start unless the user passes `--allow-emulation`.

## Private link

The gateway's QEMU process listens on a Unix socket inside a directory that only the user can open. The desktop's QEMU process connects to it. Each Ethernet frame between the two machines crosses that socket, and no host network interface is involved.

## Gateway

The gateway offers four SOCKS ports on the private link. Each port isolates circuits in its own way:

| Port | Used for | Isolation |
| --- | --- | --- |
| 9050 | General programs | By destination address and port |
| 9051 | Git, curl and Python | By destination address |
| 9052 | Tor Browser | By the SOCKS user name and password that Tor Browser sets for each site |
| 9053 | Everything else | By client protocol |

The firewall drops everything by default. Only the `tor` user may open connections, and never to private ranges or the host. Bridges that must look up names may reach QEMU's name server, and Snowflake and conjure may send UDP. Those rules are added only when such a bridge is chosen.

Bridge lines reach the gateway through QEMU's `fw_cfg` device, read from a pipe, so they never appear in the process list or in a file. The guest program checks every line before it writes the Tor settings.

If the firewall fails to load, the network and the Tor software do not start.

## Desktop

The desktop starts labwc as the user `user` on a virtual screen of 1440 by 900. Host name, user name, locale, time zone and machine ID are the same for everyone. It has no setuid programs, no `sudo`, no listening services, no default route and no name server.

| Place | Kind | Limit |
| --- | --- | --- |
| `/` | Read-only disk under an overlay in memory | 25% of memory |
| `/home` | Memory | 40% of memory |
| `/tmp` | Memory | 20% of memory |
| Swap | Compressed memory | Half of memory, 2 GB at most |

Tor Browser uses port 9052. `curl`, `git` and Python's `requests` use port 9051 through `ALL_PROXY`. Programs that ignore that setting have no route.

AppArmor confines Tor Browser to its own files, its profile and `Downloads`. The PDF and image viewers cannot use the network.

## Signed images

A manifest lists the version, kernel command line, and the SHA-256 hash of each kernel, initrd and disk image. The command line contains the dm-verity root hash. The host program checks the manifest's signature against a public key compiled into it, checks every hash, and refuses older versions. Only then does it start a machine.

## Host and guest channel

Each machine has one virtio-serial port to the host program. The protocol is versioned and length-limited, and it carries only Tor status, circuit information, health and approved file export.

## Status

[PROGRESS.md](../PROGRESS.md) says which of these parts exist today.
