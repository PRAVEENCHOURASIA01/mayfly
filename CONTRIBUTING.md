# Contributing

## Set up

Install Rust, QEMU, shellcheck, gitleaks, cargo-audit, cargo-deny and Python 3. Then run:

```bash
./scripts/check.sh
```

It runs formatting, lints, tests, dependency policy, secret scanning and the comment check in parallel. CI runs the same checks.

To lint the Windows and Linux code from another system, add the targets once:

```bash
rustup target add --toolchain stable x86_64-pc-windows-msvc x86_64-unknown-linux-musl
```

## Rules

- Write no comments in code. Use clear names, and put explanations in `docs/`.
- Do not add stubs, disabled tests, or `unwrap()` on paths that can fail at run time.
- Never show a value in the interface that does not come from a real source.
- Never weaken a security rule or a test to make a build pass.
- Label a platform experimental until the full test suite has passed on real hardware.
- Use [Conventional Commits](https://www.conventionalcommits.org), and keep each commit small.
- Record engineering decisions in [docs/DECISIONS.md](docs/DECISIONS.md).

## What is out of scope

Mayfly does not accept exploit tools, malware, directories of onion services, or changes to Tor Browser.

## Licence

Contributions are accepted under GPL-3.0-or-later.
