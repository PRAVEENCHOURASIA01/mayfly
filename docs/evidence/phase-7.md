# Phase 7 evidence: performance

Run on 2026-12-25 on the development Mac (Apple M5, 10 cores, 16 GB, macOS 27.3, QEMU 11.2.0, HVF) with images at release compression and no other heavy work running. [PERFORMANCE.md](../PERFORMANCE.md) explains each figure.

```text
PASS  the download is under 1500 MB: 777 MB for arm64, the program included
PASS  the dashboard is visible in under 300 ms: 18 ms in the middle of 5 starts, 50 ms at most
PASS  the desktop is usable within 25 s, without the Tor network's part: 3.3 3.5 3.3 s
INFO  connected through the Tor network after 15.7 s, which depends on the relays
PASS  an idle session without a window uses under 5% of the processor: 1.0% of one core, 0.10% of all 10
INFO  memory held by 3 processes: 1389 MB
INFO  connected through the Tor network after 14.5 s, which depends on the relays
PASS  an idle session in its window uses under 5% of the processor: 1.7% of one core, 0.17% of all 10
INFO  memory held by 3 processes: 1547 MB
PASS  a burn stops both machines in under 1000 ms: 6 9 7 7 20 ms
PASS  the whole `mayfly burn` command is as quick: 28 38 37 28 41 ms
```

An earlier run was stopped because one session made no progress for minutes. The Tor software was waiting for a relay that had stopped answering, and it went on by itself after 5 minutes and 17 seconds. Mayfly now explains that after one minute, and the script no longer waits for the Tor network where the figure does not need it.
