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

## Signed images

A manifest lists the version, kernel command line, and the SHA-256 hash of each kernel, initrd and disk image. The command line contains the dm-verity root hash. The host program checks the manifest's signature against a public key compiled into it, checks every hash, and refuses older versions. Only then does it start a machine.

## Host and guest channel

Each machine has one virtio-serial port to the host program. The protocol is versioned and length-limited, and it carries only Tor status, circuit information, health and approved file export.

## Status

[PROGRESS.md](../PROGRESS.md) says which of these parts exist today.
