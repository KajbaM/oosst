## Why

The station pauses a session when its disk is almost full (NFR-REL-014). The user then wants to save sessions on another device before a delete. The export of the `.oosst` session file wrote a temporary file on the disk of the station first. On a completely full disk, the export failed.

## What Changes

- The station makes the `.oosst` session file in memory. The export writes nothing to the disk.
- The gap "export to another location" of docs/14 §10 is closed: each export is a download of the browser.

## Capabilities

### Modified Capabilities
- `data-storage`: FR-DATA-004 has the scenario "Export on a full disk".

## Impact

`history/archive.rs`, `archive_api.rs`, the `rusqlite` feature `serialize`. The content of the file does not change. The import still uses a temporary file, because it needs free space for the session anyway.
