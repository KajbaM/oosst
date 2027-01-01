# Security policy

## Supported versions

Security fixes go into the newest release.

## Report a vulnerability

Do not open a public issue for a security problem. Use the private vulnerability report of the project on GitHub ("Security" tab → "Report a vulnerability"). Tell us:

- the version and the operating system,
- what an attacker can do,
- how to reproduce it.

We answer within 7 days and tell you when the fix is released.

## Design notes

- OOSST makes no outbound network connections (NFR-SEC-002), with one exception: a range hub (`--hub`) connects to the stations that it found or that you added. It uses only loopback, private and link-local addresses (ADR-023).
- The station listens on `127.0.0.1` by default. LAN access needs pairing with a token, and the owner controls it (Settings → Station → Network).
