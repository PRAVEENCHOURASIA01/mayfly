# Performance

Measured on 2026-12-25 with `scripts/performance.py` on one computer: a MacBook with an M5 processor, 10 cores and 16 GB of memory, macOS 27.3, QEMU 11.2.0 with HVF, and the default profile with a 4 GB desktop. The images were compressed as they are for a release.

Other computers will give other numbers. Linux and Windows have been measured only on CI machines, which share their hardware, so they are not listed here.

| Target | Limit | Measured | Result |
| --- | --- | --- | --- |
| Dashboard visible after `mayfly up` | 300 ms | 18 ms in the middle of 5 starts, 50 ms at most | Met |
| Desktop usable, without the Tor network's part | 25 s | 3.3, 3.5 and 3.3 s | Met |
| Download for one processor type, with the program | 1.5 GB | 777 MB | Met |
| Processor use of an idle session, of the whole computer | 5% | 0.10% without a window, 0.17% with one | Met |
| Burn, until both machines have stopped | 1 s | 6, 9, 7, 7 and 20 ms | Met |

## More figures

| What | Measured |
| --- | --- |
| Processor use of an idle session, of one core | 1.0% without a window, 1.7% with one |
| The whole `mayfly burn` command | 28 to 41 ms |
| Memory held by both machines and `mayfly`, idle | 1.4 GB without a window, 1.5 GB with one |
| Connected through the Tor network | 15.7 and 14.5 s |

## How each figure is taken

- **Dashboard:** a real terminal, from the key press to the first complete screen.
- **Usable:** from the start of the program until the desktop reports that its screen accepts windows. The image check is part of it.
- **Idle:** the processor time of `mayfly` and both QEMU processes over 20 seconds, starting 15 seconds after the session is ready.
- **Burn:** `mayfly` measures from the order until both processes are gone. The command's own time is measured from outside.

## What depends on the Tor network

The time to connect depends on the relays, which are new in each session. In an earlier run on the same day one session took 5 minutes and 17 seconds: a relay stopped answering in the middle of a download, and the Tor software waits 5 minutes before it tries another. Mayfly now says so after a minute without progress.
