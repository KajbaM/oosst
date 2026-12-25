### Changed

- The Settings page of a coach shows only the fields that a coach can change (FR-NET-003, `network-limits`).

### Security

- Only the owner can change the storage settings, for example the number of backups to keep. Before, a paired coach could also change them (FR-NET-003, `network-limits`).
- The station reads at most 4 KB of a pairing request, and one client can have at most 64 stream channels (NFR-SEC-003, `network-limits`).
- A lane can no longer sign a browser out of the range hub (FR-HUB-004, `network-limits`).
