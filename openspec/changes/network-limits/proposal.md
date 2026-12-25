## Why

A review of the network code on 2026-12-25 found four small defects.

1. docs/17 §2 says that a coach cannot change the data management. The station accepted a change of the `storage` settings from a coach, for example `storage.backups_keep` 0, which deletes the automatic backups. The Settings page also showed a coach the network and station fields, which the station then refused.
2. The station read up to 2 MiB of a pairing request before the rate limit of the pairing. A client without a token can send this request.
3. A client could subscribe to an unlimited number of invented channel names, and the station kept each name in memory.
4. A lane could sign a browser out of the hub: the relay did not see the code `revoked` when the lane wrote it with a JSON escape.

## What Changes

- Only the owner can change the settings groups `network`, `station` and `storage`. The Settings page shows a coach only the fields that a coach can change.
- A body of a pairing route has at most 4 KB, else the answer is 413 `too_large`.
- One client can have at most 64 channels, else the answer is `invalid_args`.
- The relay of the hub also finds an escaped `revoked` or `unauthorized`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `network`: FR-NET-003, one scenario.
- `nfr-security`: NFR-SEC-003, two scenarios. This delta contains the delta of the open change `session-file-limits`.
- `hub`: one scenario of FR-HUB-004 in the delta of the open change `multi-station-hub`.

## Impact

- `crates/oosst-station/src/` (`access.rs`, `router.rs`, `ws.rs`, `hub_relay.rs`) and the Settings page. No change of the database.
