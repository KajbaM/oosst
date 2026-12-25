## Why

A review before the release 0.9.0 (2026-12-25) found three defects in the import of a `.oosst` session file. The file can come from another person or, on a hub, from a lane.

1. The import took the list of tables from the file. A prepared file could add a row to each table of the library, also to `paired_client`. Then another device had access to the station after the next start.
2. The answer of an attachment had the type that the file gives. An HTML attachment could run as a page of the station.
3. The hub did not compare the session in a collected file with the session that it asked for. A lane could replace a session of another lane.

## What Changes

- The import takes the list of tables from the library. It refuses a file with a view, a trigger or a virtual table that no OOSST library has.
- An attachment with a type that the station does not write is a download with the type `application/octet-stream`. The station writes only `audio/wav`.
- The hub refuses a file of another session.

Session files of all earlier versions import as before.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `data-storage`: FR-DATA-005, the limits of a prepared file.
- `nfr-security`: NFR-SEC-003, the answer of an attachment.

The scenario for the session id of a collected file is in the open change `multi-station-hub` (FR-HUB-007), because the main specs do not have this requirement yet.

## Impact

- `crates/oosst-station/src/history/archive.rs`, `archive_api.rs`, `sessions_api.rs`, `hub_collect.rs`
- No change of the database schema, the file format or the settings.
