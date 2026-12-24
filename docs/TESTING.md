# Testing

These tests decide whether Mayfly works. Evidence is saved for each run. A test that has not run on a platform is reported as not run, never as passed.

| # | Test | Passes when |
| --- | --- | --- |
| 1 | As root in the desktop, try direct TCP, UDP, ICMP, DNS and IPv6, and try to reach the host and local network | Every attempt fails |
| 2 | Capture the gateway's outside traffic | Every destination is a known Tor relay, directory server or configured bridge |
| 3 | Stop the Tor software during a download | All desktop traffic stops |
| 4 | Write a unique marker in a session, end it by normal exit, burn, crash and forced quit, then search the host | The marker is not found. The report lists what was and was not searched |
| 5 | Change one byte in each signed file, then offer an older release | Boot is refused each time |
| 6 | Compare two sessions | Hostname, locale, time zone and window size match, and no identifiers carry over |
| 7 | Fuzz the guest channel parser, then run 50 start and stop cycles | No crash, and no leaked process, socket or file |
| 8 | Install, run, update and uninstall | Works on each supported platform |

## Results

| # | macOS arm64, HVF | Linux x86_64, KVM in CI | Linux arm64 | Windows x86_64 |
| --- | --- | --- | --- | --- |
| 1 | Pass | Pass | Not run | The built-in check with 26 probes passes. The attack as root was not run |
| 2 | Pass | Pass | Not run | Not run |
| 3 | Pass | Pass | Not run | Not run |
| 4 | Pass | Pass | Not run | Not run |
| 5 | Pass | Pass | Not run | Not run |
| 6 | Pass | Pass | Not run | Not run |
| 7 | Pass | Pass | Not run | Not run |
| 8 | Pass | Pass on Ubuntu | Not run | Pass in CI |

Evidence: [Phase 1](evidence/phase-1.md), [Phase 2](evidence/phase-2.md), [Phase 3](evidence/phase-3.md), [Phase 4](evidence/phase-4.md), [Phase 5](evidence/phase-5.md), [Phase 6](evidence/phase-6.md), [Phase 7](evidence/phase-7.md), [Phase 8](evidence/phase-8.md), [Phase 10](evidence/phase-10.md).

## Running them

| Script | Tests | Time on the development Mac |
| --- | --- | --- |
| `scripts/vm_tests.sh` | 1 to 7 with the real images, except fuzzing. Runs the suites below that do not disturb each other at the same time | About 200 s |
| `scripts/gateway_test.sh` | 1 to 3 with a minimal desktop, directly and through obfs4 | About 60 s |
| `scripts/desktop_test.sh` | 1, 2, 3 and 6 with two real sessions. With `MAYFLY_TEST_WINDOW=yes`, the second one opens a real window | About 75 s |
| `scripts/marker_test.sh` | 4 | About 30 s |
| `scripts/signature_test.sh` | 5, every signed file | About 20 s |
| `scripts/session_test.sh` | 5 and 7 with the real program: every command, crashes, signals, 50 cycles, and a desktop that floods the channel or speaks for the gateway | About 110 s |
| `scripts/console_test.py` | The dashboard in real terminals: compares every value with `mayfly status --json`, uses the keys, closes the window, and times the first screen. Needs `tmux` | 35 to 65 s |
| `scripts/install_test.py <arch> <images>` | 8: the public install command at a real terminal, a second run, a session, an update and the removal. First it offers the installer a changed manifest, one signed by another key, and a program with one changed bit, and at the end an older signed release. Runs on all three systems | About 35 s |
| `scripts/public_test.py <version>` | 8, with a published release: the public command on a clean CI machine, a session, an update check through the Tor network and the removal. Started by the workflow **Public install** | Passed with 0.1.0. [Evidence](evidence/phase-10.md) |
| `scripts/verify_release.sh <version>` | Downloads every file of a release and checks its hash, signature and attestation | Passed with 0.1.0. [Evidence](evidence/phase-10.md) |
| `scripts/program_test.py <arch> <home>` | Every command of the real program, also on Windows, and that no port is open on this computer | About 115 s |
| `scripts/formula_test.sh <program>` | Installs, tests and removes the Homebrew formula. It runs only on a CI machine, because it changes Homebrew | About 60 s in CI |
| `scripts/performance.py` | Measures the performance targets. Run it on a quiet computer | About 130 s, and longer when the Tor network is slow |
| `site/tools/check.mjs` | Reads every built page of the website: links, policy, requests to other sites, inline code, the required notices, and claims that go too far | Under 1 s |
| `site/tools/lighthouse.py [address]` | Lighthouse on four pages, 95 or more in every category, with the one exception in [Decision 47](DECISIONS.md) | About 25 s |
| `scripts/update_test.sh` | 8, the update part: damaged, longer, missing, changed and older releases from a local server | About 25 s |
| `vmtests courier` | Downloads files through a gateway without a desktop and compares them with direct downloads | About 65 s |
| `scripts/fuzz.sh` | 7, all three parsers at the same time | About 65 s |
| `scripts/bridge_test.sh` | Connects through each kind of built-in bridge | About 100 s |

The tests use the real Tor network, which can stall. Tor itself waits 5 minutes for a relay that stopped answering during the first download, and 60 seconds for a circuit until it has learned a better limit. The tests wait a little longer than that, so a stall makes a run slow but does not fail it.

Build the program and the harness first with `cargo build --features mayfly-os/diagnostics --bin mayfly --example vmtests`. That feature adds test keys, consoles and packet capture. Released builds do not contain it.
