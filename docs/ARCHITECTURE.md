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

Bridge lines reach the gateway through QEMU's `fw_cfg` device, read from a pipe, so they never appear in the process list or in a file. Windows has no such pipe, so there they are [a file in the session's folder](DECISIONS.md#43-bridge-lines-are-a-file-in-the-sessions-folder-on-windows). The guest program checks every line before it writes the Tor settings.

If the firewall fails to load, the network and the Tor software do not start.

## Desktop

The desktop starts labwc as the user `user` on a virtual screen of 1440 by 900. The window on the host scales that picture and [does not change it](DECISIONS.md#41-every-desktop-has-the-same-screen-whatever-window-it-is-in). Host name, user name, locale, time zone and machine ID are the same for everyone. It has no setuid programs, no `sudo`, no listening services, no default route and no name server.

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

Each machine has one virtio-serial port to the host program. The protocol is versioned and length-limited, and it carries only Tor status, circuit information, health, isolation probes and approved file export. [Decision 24](DECISIONS.md#24-the-guest-channel) describes the format.

## Supervisor

`mayfly up` holds the session. One thread owns both machines and handles every event in order: guest messages, commands, sleep and exits.

| Event | What happens |
| --- | --- |
| Isolation check finds an open path | The session ends |
| Desktop window closes | The session ends |
| Gateway stops | The session ends |
| This computer goes to sleep | The session ends, unless `--keep-on-sleep` was given |
| Ctrl+C | A warning about unsaved work. A second press within five seconds burns the session |
| Terminal closes, or the program is told to stop | The session burns at once |
| `mayfly` itself is killed | QEMU notices and stops. On Windows, a job object stops it. The next start removes the session's folder |

`mayfly status`, `newid`, `leaktest`, `export` and `burn` talk to the supervisor through a Unix socket in the session's folder, which only the user can open. If the supervisor does not answer `burn` within two seconds, `burn` kills both machines itself.

An exported file is encrypted with age in the `mayfly export` process before anything is written to this computer's disk.

## Dashboard

`mayfly up` shows a dashboard when it runs in a terminal, and plain lines otherwise or with `--plain`. Both are views of the supervisor's state and can only send it the orders that `burn`, `newid` and `leaktest` send. The view runs on the main thread, the supervisor on another, and keys arrive from a third. If drawing fails, the session is burned.

The animation at the end starts only after the supervisor has finished, which means that both machines are gone and the session folder is removed. [DESIGN.md](DESIGN.md) says where each value comes from.

## Updates

Nothing is checked or downloaded until you run `mayfly update`. It then works in this order:

1. It verifies the installed images and starts only the gateway. No desktop runs, and no session can start at the same time.
2. It joins the private link in the desktop's place, with a small network stack inside `mayfly`, and connects to SOCKS port 9053.
3. It runs the system's `curl` through that port. The gateway looks up every name.
4. It downloads the signed manifest and checks its signature, architecture and release number.
5. It downloads the files whose hashes are not installed already, stops at the size the manifest gives, and checks each hash.
6. It swaps the image folders. If that is interrupted, the next session or update puts the old folder back.
7. If the installer placed the `mayfly` program itself, it replaces that too. Otherwise it tells you to use your package manager.

The first download has no gateway to use, so it needs `--direct`, which your network can see.

## Status

[PROGRESS.md](../PROGRESS.md) says which of these parts exist today.
