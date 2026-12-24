# Decisions

Each entry records what was decided, why, and what it costs.

## 1. Keep the name Mayfly, publish the crate as `mayfly-os`

Checked on 2026-12-24. Homebrew has no `mayfly` formula or cask. On crates.io, `mayfly` belongs to an unrelated serverless platform, and several GitHub projects use the word. The command stays `mayfly`, and the crate name `mayfly-os` is free. Free alternatives on crates.io and Homebrew: `subimago`, `dayfly`, `duskfly`.

## 2. Sign with Ed25519 keys in SSH signature format

`ssh-keygen -Y verify` is already present on macOS, on Windows 10 and 11, and on nearly every Linux distribution. The installers can therefore check a signature before they install anything. minisign and GPG would each need an extra install before the first check. The key is protected with a passphrase.

## 3. Require QEMU 8.0 or newer

The `stream` network backend that carries the private link arrived in QEMU 7.2. Requiring 8.0 leaves room for fixes to it, and Ubuntu 24.04, Debian 13, Homebrew and current Windows builds all provide newer versions.

## 4. Tie each machine's life to the host program

QEMU's `-run-with exit-with-parent=on` makes the machine exit when `mayfly` exits, even after a forced quit. The option works on Linux and macOS in QEMU 11.2. Older QEMU versions on Linux use the kernel's parent-death signal instead. macOS requires a QEMU with the option. Windows needs a job object, which is not built yet, so Mayfly refuses to start a machine there.

## 5. Use `sysinfo` for memory figures

Reading available memory correctly differs on each system. `sysinfo` is maintained, supports all three, and is used with only its `system` feature.

## 6. Allow three `unsafe` calls on Windows

The Windows Hypervisor Platform library is absent when the feature is off, so linking to it normally would stop `mayfly` from starting at all. It is loaded at run time from the system folder only.

## 7. Pin CI actions by commit

Workflow files contain full commit hashes. Because code has no comments, the matching versions are listed in [PINS.md](PINS.md).

## 8. Run local checks in parallel

`scripts/check.sh` starts every check at once with separate build folders. The full set takes about 11 seconds on the development machine after the first build.

## 9. Turn off core dumps in the host program on macOS

QEMU on macOS refuses `dump-guest-core=off` with "Dumping guest memory cannot be disabled on this host". `mayfly` therefore sets its own core-dump limit to zero before it starts QEMU, and both machines inherit it. Linux uses both methods.

## 10. Two kernels

The gateway uses Debian's cloud kernel, which has no USB, sound or graphics drivers. The desktop needs the standard Debian kernel for the virtio display driver, with unused modules removed from its image.

## 11. Give every isolation probe a control

A probe that is itself broken reports "closed" and looks like success. The isolation test therefore runs each kind of probe against something that must answer, and fails if a control fails. This caught a wrong IPv6 setup in the first version of the test.

## 12. Every CI step runs in `bash` with `pipefail`

GitHub's default shell ignores a failure on the left side of a pipe. The first KVM isolation run had one failed control, and the job still went green because its output was piped to `tee`. Every workflow now sets `shell: bash`, which turns `pipefail` on.

## 13. Report a probe as not run when the host cannot perform it

GitHub's runners block ping. The desktop's ping probe proves nothing there, so the harness first checks whether the host itself can ping, and otherwise prints `NOT RUN`.

## 14. Use the Tor Project's own build of the Tor software

The gateway uses the signed Tor Expert Bundle instead of Debian's `tor` package. On 2026-12-24 the bundle held 0.4.9.18 and Debian 13 held 0.4.9.15. The bundle also carries the maintained bridge transports and the official built-in bridge list, so one signature covers all of it.

## 15. Build arm64 images locally in a Debian machine

`scripts/builder.sh` runs a Debian 13 machine under QEMU on the development Mac, for quick image changes. CI builds remain the only source of released images.

## 16. Judge the ping control by the socket QEMU uses

The first version of the check in decision 13 ran the host's `ping` program, which has privileges that QEMU lacks. On one CI runner `ping` worked and QEMU's ping did not, so the control failed. The check now opens the same unprivileged ping socket as QEMU. CI also allows that socket, so the probe runs wherever the network lets it.

## 17. Desktop programs

| Purpose | Program | Reason |
| --- | --- | --- |
| Window manager | labwc | Required: floating windows on Wayland |
| Panel | Waybar | Shows open windows and starts the program list |
| Program list | fuzzel | Small and works with the keyboard |
| Terminal | foot | Small and native to Wayland |
| Files, text, archives | Thunar, Mousepad, Xarchiver | They share the GTK 3 libraries, so they add little size |
| PDF, images | zathura, imv | Small, and each runs under an AppArmor profile without network access |

The desktop is drawn with wlroots' software renderer, because the machine has no graphics card to share with the host.

## 18. Install Tor Browser in its packaged mode

An empty file named `is-packaged-app` next to the browser is the Tor Project's own switch for system packages. The browser then keeps its profile in the home folder, so its program files stay on the verified read-only disk and belong to root. Every other file is the signed download. The desktop test hashes them inside the running machine and compares the result with the signed archive.

`TOR_PROVIDER=none`, `TOR_SOCKS_HOST` and `TOR_SOCKS_PORT` are the browser's own settings for using an existing SOCKS port. With them it starts no Tor process of its own, and it still sends a separate SOCKS user name for each site.

## 19. No setuid programs and no default route

Every setuid and setgid bit is removed when an image is built, and the session runs with `NoNewPrivileges`. The desktop has no default route and no name server, so a program that ignores the SOCKS settings fails at once.

## 20. Our own AppArmor profiles only

Debian's `apparmor` package ships profiles for about seventy programs that the desktop does not have. They are removed. Two profiles remain: one for Tor Browser, one for the PDF and image viewers.

## 21. Refuse a damaged release history

The host program remembers the newest release number it has accepted. If that record is unreadable, it reports an error instead of starting again from nothing, because a fresh start would accept an old release.

## 22. Name the modules in the startup disk

mkosi's default list left out the CRC32C module that erofs needs with Debian's standard kernel, and the desktop stopped during boot. The list is now explicit. It also includes the processor's SHA-256 instructions, which dm-verity uses for every block it reads.

## 23. Two compression levels

Released images use zstd level 15. `MAYFLY_QUICK_IMAGE=1` uses level 1, which cuts a local build from more than five minutes to under one. CI uses the quick level on each push. Image sizes are only reported from full builds.
