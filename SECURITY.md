# Security policy

Mayfly has not been independently audited.

## Report a vulnerability

Use [GitHub private vulnerability reporting](https://github.com/PRAVEENCHOURASIA01/mayfly/security/advisories/new). Do not open a public issue for a vulnerability.

Include the Mayfly version, the host system, what you did, and what happened. Remove personal data, and never attach a packet capture of real activity.

One person maintains Mayfly, so there is no guaranteed response time.

## Which reports matter most

- Traffic from the desktop that reaches the internet, the host or the local network without passing through the Tor software
- Session data left on the host disk by Mayfly after a session ends
- A changed or older image that boots without an explicit override
- Input from a virtual machine that crashes or controls the host program
- Anything that makes `mayfly doctor` or the dashboard report a safer state than the real one

[The limitations document](docs/LIMITATIONS.md) lists known weaknesses. A new way to exploit one is still worth reporting.

## Supported versions

Only the newest release receives fixes. `mayfly update --check` says whether yours is the newest.
