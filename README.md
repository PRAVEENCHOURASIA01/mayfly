# Mayfly

A disposable private desktop that you start from a terminal. `mayfly up` opens a throwaway Linux desktop whose only path to the internet is the Tor™ network. Closing it discards the session.

> **Status: in development. There is no release to install yet.** Do not rely on this code for your safety. [PROGRESS.md](PROGRESS.md) lists what is built and what has been tested.

Not independently audited.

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

## Platforms

| Host | Status |
| --- | --- |
| macOS arm64 | Experimental |
| Linux x86_64 | Experimental |
| Linux arm64 | Experimental |
| Windows x86_64 | Experimental |

A platform stays experimental until the full test suite passes on real hardware.

## Build from source

You need Rust 1.95 or newer and QEMU 8.0 or newer.

```bash
git clone https://github.com/PRAVEENCHOURASIA01/mayfly
cd mayfly
cargo run --release -- doctor
```

`mayfly doctor` is the only command so far. It reports whether this computer can run a session.

## Security

Report a vulnerability privately: see [SECURITY.md](SECURITY.md).

## Licence and credits

Mayfly is free software under [GPL-3.0-or-later](LICENSE).

Tor is a trademark of The Tor Project; all rights reserved. The official site is [torproject.org](https://www.torproject.org). This product is not endorsed or sponsored by, or affiliated with, the Tor Project.
