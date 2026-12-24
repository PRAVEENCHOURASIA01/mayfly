# Mayfly

A disposable private desktop that you start from a terminal. `mayfly up` opens a throwaway Linux desktop whose only path to the internet is the Tor™ network. Closing it discards the session.

> **Status: experimental on every platform.** Do not rely on Mayfly alone for your safety. [PROGRESS.md](PROGRESS.md) lists what is built and what has been tested.

Not independently audited. Website: <https://praveenchourasia01.github.io/mayfly/>

## What it is for

Privacy, research, journalism, censorship resistance and shared laptops.

## What it does not do

Mayfly does not make anyone untraceable, and it cannot protect you on a computer that is already compromised. Websites you sign in to still know who you are. If your safety depends on your privacy, use [Tails](https://tails.net) from a USB drive on hardware you trust.

Read [the limitations](docs/LIMITATIONS.md) and [the threat model](docs/THREAT-MODEL.md) before you use it.

## How it works

Each session runs two virtual machines on your computer.

| Machine | Role | Network |
| --- | --- | --- |
| Gateway | Runs the Tor software and a firewall | One card to the internet, one to the private link |
| Desktop | Runs the programs you use | One card, connected only to the private link |

The desktop has no other network card, so a program that ignores proxy settings has nowhere to send its traffic. [The architecture document](docs/ARCHITECTURE.md) explains each part.

## Install

macOS and Linux:

```bash
curl -fsSL https://praveenchourasia01.github.io/mayfly/install.sh | sh
```

Windows, in PowerShell:

```powershell
irm https://praveenchourasia01.github.io/mayfly/install.ps1 | iex
```

Homebrew:

```bash
brew tap praveenchourasia01/mayfly https://github.com/PRAVEENCHOURASIA01/mayfly
```

```bash
brew install praveenchourasia01/mayfly/mayfly
```

Then `mayfly doctor` checks your computer, and `mayfly up` starts a session. The installer checks the signature of the release before it uses anything from it. [The website](https://praveenchourasia01.github.io/mayfly/install/) shows how to read the script first and how to check a release by hand.

## Platforms

| Host | Status |
| --- | --- |
| macOS arm64 | Experimental. Every test passes on one MacBook |
| Linux x86_64 | Experimental. Every test passes on a CI machine, none has run on a real computer |
| Linux arm64 | Experimental. It builds, but no session has been run |
| Windows x86_64 | Experimental. Install, sessions and commands pass on a CI machine. The network attack and disk search tests have not been run |

[TESTING.md](docs/TESTING.md) has the results test by test.

## Build from source

You need Rust 1.95 or newer and QEMU 8.0 or newer.

```bash
git clone https://github.com/PRAVEENCHOURASIA01/mayfly
cd mayfly
cargo run --release -- doctor
```

Such a build accepts the images of a release. `cargo run --release -- update --direct` downloads them, without the Tor network the first time, so your network can see that. [TESTING.md](docs/TESTING.md) explains how to build and test everything yourself.

## Commands

| Command | What it does |
| --- | --- |
| `mayfly up [--lite] [--full-screen] [--bridge obfs4]` | Starts a session and shows its dashboard |
| `mayfly status` | Shows the running session |
| `mayfly newid` | Rebuilds the desktop with new circuits |
| `mayfly burn` | Kills the session at once |
| `mayfly export <file>` | Copies one file out, encrypted with age |
| `mayfly leaktest` | Looks for paths around the Tor network and shows the evidence |
| `mayfly bridge` | Chooses how new sessions reach the Tor network |
| `mayfly doctor` | Checks this computer |
| `mayfly verify` | Checks the signature and hashes of the images |
| `mayfly update [--check]` | Downloads the newest signed release through the Tor network, only when you ask |
| `mayfly uninstall` | Removes everything Mayfly created |

### The desktop window

The desktop opens in a window of its own. On macOS that window starts small: drag its corner, use its green button, or start with `--full-screen`. Its size changes nothing inside the desktop, which always has a screen of 1440 by 900.

| System | Leave or enter full screen | Release the mouse and keyboard |
| --- | --- | --- |
| macOS | Control+Option+G, then Command+F | Control+Option+G |
| Linux and Windows | Ctrl+Alt+F | Ctrl+Alt+G |

### The dashboard

`mayfly up` fills the terminal with what the session is doing: the relays in use by country, traffic, the isolation check, the image check, memory and time. Every value is measured. The same values are in `mayfly status --json`.

Press `?` for the keys and `:` for commands. `q` asks before it ends the session, `:burn` does not. It needs a terminal of at least 80 by 24.

| Option | Effect |
| --- | --- |
| `--plain` | Prints lines instead |
| `--no-anim` | Leaves out the 0.6 second animation at the end. The machines are already gone when it starts |
| `--theme dusk`, `nymph` or `dawn` | Colours for this session. `t` changes them and remembers the choice |
| `NO_COLOR=1` | No colour codes at all |

## Security

Report a vulnerability privately: see [SECURITY.md](SECURITY.md). [The self-review](docs/SELF-REVIEW.md) lists what its author found and fixed before the first release. It is not an audit.

## Licence and credits

Mayfly is free software under [GPL-3.0-or-later](LICENSE).

Tor is a trademark of The Tor Project; all rights reserved. The official site is [torproject.org](https://www.torproject.org). This product is not endorsed or sponsored by, or affiliated with, the Tor Project.
