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
| 1 | Pass with a test desktop | Not run | Not run | Not run |
| 2 | Pass | Not run | Not run | Not run |
| 3 | Pass with a test desktop | Not run | Not run | Not run |
| 4 to 8 | Not run | Not run | Not run | Not run |

Evidence: [Phase 1](evidence/phase-1.md), [Phase 2](evidence/phase-2.md).
