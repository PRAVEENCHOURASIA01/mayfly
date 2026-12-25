# Decisions

Each entry records what was decided, why, and what it costs.

## 1. Keep the name Mayfly, publish the crate as `mayfly-os`

Checked on 2026-12-24. Homebrew has no `mayfly` formula or cask. On crates.io, `mayfly` belongs to an unrelated serverless platform, and several GitHub projects use the word. The command stays `mayfly`, and the crate name `mayfly-os` is free. Free alternatives on crates.io and Homebrew: `subimago`, `dayfly`, `duskfly`.

## 2. Sign with Ed25519 keys in SSH signature format

`ssh-keygen -Y verify` is already present on macOS, on Windows 10 and 11, and on nearly every Linux distribution. The installers can therefore check a signature before they install anything. minisign and GPG would each need an extra install before the first check. The key is protected with a passphrase.

## 3. Require QEMU 8.0 or newer

The `stream` network backend that carries the private link arrived in QEMU 7.2. Requiring 8.0 leaves room for fixes to it, and Ubuntu 24.04, Debian 13, Homebrew and current Windows builds all provide newer versions.

## 4. Tie each machine's life to the host program

QEMU's `-run-with exit-with-parent=on` makes the machine exit when `mayfly` exits, even after a forced quit. The option works on Linux and macOS in QEMU 11.2. Older QEMU versions on Linux use the kernel's parent-death signal instead. macOS requires a QEMU with the option. On Windows, `mayfly` puts itself into a job object that ends every process in it when its last handle closes. Only `mayfly` holds that handle, so Windows closes it however `mayfly` ends.

## 5. Use `sysinfo` for memory figures

Reading available memory correctly differs on each system. `sysinfo` is maintained, supports all three, and is used with only its `system` feature.

## 6. Allow a few `unsafe` calls

`unsafe` code appears only around system calls that have no safe wrapper: the parent-death signal on Linux, sleep notices on macOS, and on Windows the hypervisor check, the job object, two clocks and the switch that turns crash dumps off.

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

## 24. The guest channel

Each machine has one virtio-serial port. A message is a version byte, a kind byte, a four-byte length and at most 32 KiB of data. Text from a guest may hold only printable ASCII, so it cannot send control codes to your terminal. The host accepts a fixed set of messages from each machine: for example, only the desktop may send a file, and only after the user asked for one. A machine that breaks a rule loses its channel, and the session shows an error.

Waiting messages are limited to 256, so a flood from a guest slows that guest and does not fill the host's memory.

## 25. One session per user

A lock file in Mayfly's data folder allows one session at a time. The system releases the lock when the program ends for any reason, so a crash never blocks the next start. The session's folder is recorded before it is created. The next start uses that record to stop leftover machines and to remove the folder.

## 26. Memory cannot be locked on macOS

QEMU's own option needs `mlockall`, which macOS does not have. Two other ways were tried on macOS 27.3:

| Attempt | Result |
| --- | --- |
| Lock a shared memory object, then give it to QEMU as `/dev/fd/N` | QEMU cannot open it: "Bad file descriptor" |
| Put guest memory in a memory file system | Mounting one needs the administrator |

Mayfly therefore shows `NOT LOCKED` on macOS, with the reason. macOS encrypts its swap. On Linux, Mayfly turns the option on when the user's limit allows it, and then reads `/proc/<pid>/status` before it shows `LOCKED`.

## 27. The leak test marks its own packets

The desktop has no default route, so a probe without one would prove nothing about the gateway. Probes carry the packet mark 77, which has a route through the gateway. Nothing else in the desktop can set that mark without administrator rights. A probe that could not be sent counts as unproved, never as passed. This computer also listens on a port of its own and counts what arrives.

## 28. Guest agents have few rights

The agents run as the user `mayfly`. The desktop's agent may read files, so that it can export one, and may send probe packets. The gateway's agent may only talk to the Tor software's control socket.

## 29. Post-quantum recipients for exports

`mayfly export --recipient` accepts age's `age1pq1` recipients, which `age-keygen` 1.3 and newer creates. The older `age1` kind is deprecated in the age library that Mayfly uses. A passphrase works with every version of age.

## 30. Machines have their own process group

Ctrl+C in a terminal reaches every program in the foreground group. If that included QEMU, the first press would kill the machines before the warning about unsaved work. The machines run in a separate group, and QEMU stops by itself when `mayfly` is gone.

## 31. Names and certificates on the gateway

Snowflake, meek, WebTunnel and conjure bridges must look up a web address and check its certificate. The gateway has the certificate list and a name server setting. The firewall still blocks every lookup unless such a bridge is in use, and then allows it only for the Tor software. Those lookups go to your normal name server, which can see the name of the web service that the bridge hides behind.

## 32. One accepted advisory

`cargo audit` fails on every warning, with one exception: [RUSTSEC-2026-0374](https://rustsec.org/advisories/RUSTSEC-2026-0374), which says that `basic-toml` is unmaintained. It is not a vulnerability report. The crate comes with the `age` library, where a macro uses it while Mayfly is compiled, to read a settings file that belongs to `age`. It is not part of the finished program. `scripts/check.sh` fails if that changes. Remove the exception when `age` stops using it.

## 33. `mayfly update` joins the private link itself

Three ways to give the update a path through the gateway were compared:

| Way | Problem |
| --- | --- |
| Run the download inside the desktop | The desktop is hostile by design, and its memory would have to hold a whole release |
| Let QEMU forward a port from this computer to the gateway | Any program on this computer could use that port, and the gateway would accept traffic from outside the private link |
| Join the private link in the desktop's place | Needs a small network stack in `mayfly` |

The third was chosen. `smoltcp` provides that stack. It works on plain buffers and needs no administrator rights. Only Ethernet, IPv4 and TCP are compiled in. The gateway keeps the same rules, because it cannot tell the difference. Frames longer than Ethernet allows close the link.

## 34. Use the system's `curl` for downloads

`curl` is part of macOS and Windows, and the installer needs it anyway. It resumes cut downloads, supports SOCKS over a Unix socket since version 7.84, and gets its security fixes from the system. Building HTTPS into `mayfly` would add a TLS library and a certificate list that only change when Mayfly does. The signature decides what is accepted, so `curl` is trusted only to fetch bytes.

Personal `curl` settings are ignored, only HTTPS is allowed, also after a redirect, and proxy variables cannot switch the proxy off. Each attempt uses a new SOCKS user name, so a retry gets a new circuit.

## 35. The manifest also lists the programs

One signature covers the images and the `mayfly` program for each platform. `mayfly update` replaces the program only when the installer recorded that it placed it there. A copy from Homebrew or from `cargo` is left alone.

## 36. Tor Browser always opens maximized

On its first start, Tor Browser gave web pages 1400x600 in some test runs and 1400x700 in others. Both are rounded sizes, but they differ. A window rule maximizes the browser when it opens. On an empty profile, Tor Browser then asks once to be made smaller, 0.2 to 0.9 seconds later, because it rounds its own window. The browser itself is unchanged.

The first answer to that was a loop in `open-browser` that repeated the maximizing with `wlrctl`. It had two faults. `wlrctl` 0.2.2 reports every window as not maximized, so the loop never ended and undid any other size the user chose. And on a busy computer the correction came late: one start in about 130 still showed 1400x652 a second after the page had opened.

`keep-maximized` replaces the loop. It listens to the window manager itself, undoes that one request within about 20 milliseconds, before a page is shown, and ends. It ends by itself after 20 seconds if the browser asks for nothing. The test starts Tor Browser eight times from an empty profile, half of them on a busy machine, reads the size for 2 seconds each time, and checks that no helper is left.

## 37. The dashboard reads the same state as `mayfly status`

The supervisor owns one state record. `mayfly status --json`, the plain view and the dashboard all read it, and nothing else. A test runs the dashboard in a real 80 by 24 terminal and compares what is on the screen with what `status --json` says at the same moment. `ratatui` draws the screen, without its default features. It only redraws cells that changed, and its test backend lets unit tests read a drawn screen.

## 38. Keys are read on their own thread

When a terminal window closes, the terminal library's reader never returns: it reads the end of the input again and again. With keys and drawing on one thread, the dashboard therefore never noticed the hangup signal, and both machines kept running after their window was gone. The live test found this. Keys now arrive from a thread of their own, so nothing the terminal does can delay a burn.

For the same reason, problems that are found while the machines stop are held back until the normal screen is there again. Printed earlier, they would vanish with the dashboard.

## 39. B612 for the desktop

The design needed a typeface made for reading measurements. IBM Plex Mono was the first idea, but Debian ships it only in `contrib`, and the images use `main` alone. B612 was made for cockpit screens, is in `main`, and has a mono and a proportional face. DejaVu stays installed for the characters it does not have.

## 40. How the desktop theme avoids Tor Browser

GTK programs could get a theme from a settings file, but Tor Browser would read the same file. The theme is therefore named only in the `GTK_THEME` variable of the desktop session, and `open-browser` removes that variable before it starts Tor Browser. Fonts that are added to the image are invisible to web pages, because Tor Browser brings its own font list. The desktop test checks both on every run.

## 41. Every desktop has the same screen, whatever window it is in

QEMU tells the guest how large the window on the host is, and the guest used that as its screen size. On macOS it also passed on the physical size and refresh rate of the real display. A test with a visible window found this, because all earlier tests hid it. Two sessions on different computers would then have looked different to programs, and websites could have seen different page sizes.

The desktop now sets its screen to 1440 by 900 itself, and QEMU's window scales that picture. The device no longer has an EDID, the block of data that describes a display. Test 6 compares a session in a real window with one that has none, and on Linux it changes the window's size first. [Programs in the desktop can still find the window's size](LIMITATIONS.md) if they look for it.

## 42. The window on Windows and Linux uses GTK

QEMU's SDL window froze on Windows with QEMU 11.2: it said "Display output is not active" and the desktop never started. The GTK window works. It opens at 640 by 480 on its own, so Mayfly gives QEMU a private GTK settings folder, inside the session's folder, that asks for at least 960 by 600. As a side effect, QEMU's window no longer reads the user's own GTK settings.

QEMU's window on macOS also opens small, and macOS does not let another program resize it without the Accessibility permission. Mayfly does not ask for that. It says that the window can be enlarged, and `--full-screen` works on every system.

## 43. Bridge lines are a file in the session's folder on Windows

QEMU reads bridge lines from its standard input on macOS and Linux, through `/dev/stdin`. Windows has no such path. There the lines are written to a file in the session's folder. The folder is removed with the session, or at the next start if `mayfly` was killed.

## 44. Installers are generated, and check before they use anything

`install.sh` and `install.ps1` are templates. `scripts/make_installers.py` puts in the public key and the address, so the tests run the same text with a test key and a local server, and the published installers have no switch that changes either.

They download the signed manifest first, check it with `ssh-keygen`, and accept the program only if its hash is in the manifest. The steps that need administrator rights are shown as the exact command and run only after a yes. Everything else goes into the user's own folders and is listed in a receipt, which `mayfly uninstall` and `mayfly update` read.

Windows passes the manifest to `ssh-keygen` as a file. Written through .NET's standard-input stream, it arrived with a byte-order mark in front, and a good signature was refused.

A running program cannot delete itself on Windows. `mayfly uninstall` starts a hidden PowerShell that waits for it to end, then removes the program and its entry in the user's `PATH`.

## 45. The Homebrew formula lives in this repository

`brew tap` accepts the address of any repository, so Mayfly needs no second one. `scripts/make_formula.py` writes the formula from the signed manifest of a release. Homebrew checks the hash in the formula, not Mayfly's signature. `mayfly` checks the signature of the images itself.

## 46. The dashboard test records the exit code itself

tmux 3.4, which Ubuntu 24.04 ships, sometimes never collects a finished program, so its exit status stays empty. On the CI machine `mayfly` had ended with code 0 after about 40 ms while tmux still showed nothing. The shell that starts `mayfly` in the test now writes the code to a file.

## 47. The site's policy stays strict, and one Lighthouse audit fails because of it

The site's Content Security Policy forbids pages from making any request of their own. Lighthouse fetches `robots.txt` from inside the page, so the policy stops that too, and the SEO score shows 92 in place of 100. `connect-src 'self'` would give the points back and would allow scripts to make requests that no page needs.

The policy stays as it is. `site/tools/lighthouse.py` prints the real scores, and accepts a low SEO score only when this one audit is the only fault and Lighthouse itself names the policy as the reason.

## 48. The simulated terminal has its own small font

The dashboard uses box, block and Braille characters. B612 Mono has none of them, and other fonts draw them in other widths, which breaks the frame. `site/tools/cells.py` draws the 271 characters at the width of B612 Mono. The file is 4.5 KB. Without web fonts, for example in Tor Browser's Safest level, the system's monospaced font draws the still picture.

## 49. A stalled start is explained, not hidden

The Tor software waits 5 minutes before it gives up on a relay that stops answering during the first download, and allows a shorter time only on test networks. One session in the performance measurements met this and needed 5 minutes and 17 seconds. Mayfly does not choose other relays by itself, because someone who can block connections could use that to steer the choice. After a minute without progress it says what is happening and how to get other relays.

## 50. TypeScript stays below version 7 for now

`@astrojs/check` 0.9.12, the newest version, accepts TypeScript 5 and 6 only. Dependabot skips TypeScript 7 until Astro's checker supports it. TypeScript is used only to check the site's code and is not part of the published pages.

## 51. The film is served by the site itself, in two formats

The site loads nothing from other places, so the film is not on a video service. It adds about 11 MB to the repository. Nothing but its still picture is loaded before someone presses play.

The first format is AV1 with Opus, which are free to decode, for systems that come without H.264. The second is H.264 with AAC for everything else. The site's policy gained `media-src 'self'` and nothing more.
