# Mayfly: rules for this repository

Read `PROGRESS.md` first for the current state and next step. `docs/ARCHITECTURE.md` describes the design, and `docs/DECISIONS.md` explains choices already made.

## Product limits

- Never claim Mayfly is untraceable, unhackable, or stops anyone from being caught.
- Never include exploit tools, malware, or a directory of onion services.
- State limits plainly in the app, README and website. Display "Not independently audited".
- Follow the Tor Project's trademark policy: use the mark as an adjective, credit it, link to torproject.org, include the non-affiliation notice, and never use it in the product name or logo.
- Ship Tor Browser unmodified.

## Architecture that must not change without proof

- Two virtual machines per session. The desktop has one network card, connected only to the private link.
- The gateway offers SOCKS ports only: no transparent proxy, forwarding, direct DNS or IPv6.
- Images are attached read-only and never with QEMU's `-snapshot`. All guest writes go to memory.
- The host checks the signed manifest before boot and refuses older versions.
- No silent fallback to software emulation. No QEMU monitor reachable over a network.
- `mayfly` runs without root or administrator rights.

## Code

- No comments in code, including YAML and shell. Explanations go in `docs/`.
- No stubs, `TODO`s, disabled tests, or `unwrap()` on paths that can fail at run time.
- Every number and status in the interface comes from a real source.
- Fix causes. Never weaken a security rule or a test.

## Workflow

- Run `./scripts/check.sh` before every push. It runs all checks in parallel.
- Keep slow work parallel, and keep measurement scripts near one minute unless accuracy needs longer.
- Small Conventional Commits. Never force-push `main`.
- Commit with the GitHub noreply address already set in this repository's git config.
- Never commit keys, tokens, packet captures or personal paths.
- Never say something works without running it. Label untested platforms experimental.
- Update `PROGRESS.md` at every phase gate, and do not pass a failing gate.
- Do not install or use Docker.

## Ask the owner before

GitHub login, an administrator password, signing-key creation, spending money, deleting anything outside the project, changing the architecture, or publishing a release. Never ask for a secret in chat, and never read or print the private signing key.
