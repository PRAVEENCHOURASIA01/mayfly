# Self-review

This is a review of Mayfly by its own author, done on 2026-12-25 before the first release. **It is not an audit.** Whoever wrote the code tends to miss the same things twice. [SECURITY.md](../SECURITY.md) says how to report what this missed.

## How it was done

The code was read from the side of an attacker, starting where outside data comes in: the guest channel, exports, the control socket, downloads, installers, the firewall, the image build and the release pipeline. Each suspicion was checked in the code or with a running session before it was listed. Each fix in the program or the installers has a test that failed before the fix.

| Severity | Meaning |
| --- | --- |
| High or critical | Reveals the host's address, runs code on the host, or boots something that is not signed |
| Medium | Weakens a promise, and needs another failure first |
| Low | Causes a wrong message, a refusal or missing information |

## Found and fixed

No high or critical finding is known.

| # | Severity | Finding | Fix |
| --- | --- | --- | --- |
| 1 | Medium | The installer accepted an older signed release. Someone who controls what the release page serves could have replaced an installed program with an old one that has known flaws. `mayfly update` already refused this | Both installers compare the release with the newest one this computer has used, and stop. `scripts/install_test.py` offers one |
| 2 | Medium | Builds for a release would have reused the compiler cache of everyday builds. A tampered cache entry could have ended up in a signed program. No release had been built yet | Release builds of the program and the guest start without a cache |
| 3 | Low | While one export waited for a slow reader, a second one could take its place. The first then failed, and a healthy desktop could be reported as compromised | The first export keeps its place until it ends. A unit test holds one open and starts another |
| 4 | Low | The release job showed the owner a list of hashes to approve, but the publishing job did not compare its files with that list | The publishing job checks the hash of the list that was shown, then every file |
| 5 | Low | If the owner published a prepared update without merging its branch, the daily check would have waited forever without saying so | The daily job fails with an explanation, which GitHub reports by email |
| 6 | Low | Package names and versions from Debian's lists went into an issue without a check of their characters | Anything else than the characters Debian allows is ignored |
| 7 | Low | A desktop could claim to use more memory than it has, and `mayfly status` and the dashboard showed the number | A figure larger than the machine's memory counts as not reported |
| 8 | Low | On a busy computer, `mayfly burn` could report a failure although both machines were gone, because the program ended before its answer was sent. The repeated tests in CI showed it after the review | The session waits up to a second until each burn has been answered. A unit test asks 50 times and expects each answer to be there |
| 9 | Low | On a busy computer, a website could see another page size for a moment after the first start of Tor Browser, which made that session look different from others. The loop that corrected the size also never ended. A test showed it while the first release was built | A small helper corrects the size before a page is shown, and ends. The test now reads the size for 2 seconds in each of 8 starts, and [Decision 36](DECISIONS.md) explains it |

## Tried, and held

- **A desktop that floods the channel.** Root in the desktop sends valid reports as fast as it can. `mayfly status` still answers, and `mayfly burn` still takes less than a second.
- **A desktop that claims to be the gateway.** It reports a finished Tor connection. Mayfly calls it compromised, closes the channel, and the session can still be burned.
- **Another computer on the network** cannot disturb the leak check. Its listener accepts connections from this computer only.
- **Text from a guest** cannot carry terminal control codes. Only printable ASCII is accepted, with a fixed length.
- **A path from the user** cannot add options to QEMU. Paths with commas or control characters are refused.
- **A changed, longer, missing or older file** is refused before boot and during an update.

## Known and accepted

[The limitations](LIMITATIONS.md) say what to do about the first three.

- A flaw in QEMU gives an attacker the rights of your user account. Only Linux has QEMU's system call filter.
- The first install trusts the website and GitHub, because that is where the public key comes from.
- A compromised gateway can reach services on the host's loopback address.
- The daily check reads Debian's package lists over HTTPS without checking their signature. It only decides whether a new build is worth starting. The build itself checks Debian's signatures.
- One person holds the signing key and approves releases, so nobody else has to agree.

## Not reviewed

- QEMU, the Linux kernel, Debian's packages, the Tor software, Tor Browser and the Rust libraries. Mayfly pins them, and checks the libraries for reported vulnerabilities on every push.
- Sessions on Linux arm64, and on Linux and Windows computers with a real screen.
- Side channels between the two machines, such as shared processor caches.
