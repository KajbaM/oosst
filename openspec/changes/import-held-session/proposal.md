# Proposal

## Why

The Windows CI run of 2026-12-04 (run 47287911788, pull request 30) failed `fr_data_005_nfr_port_005_export_import_identical_conflict_and_replace`: after a Replace import, the stored title was "Renamed" and not "Archive". A sleep of 2.5 s after the Replace makes the failure occur on Linux each time.

Two faults cause it:

1. The import writes to the library on the history writer, but the session actor still holds the ended session (A5). The periodic save of the actor (each `storage.stream_flush_ms`, 1000 ms) writes the old session over the imported one.
2. The periodic save also writes an ended session that did not change. Each save gives a new `snapshot_json` (`now_us` moves) and a new `updated_utc`. Then an import of a file that was exported from the session is not "identical".

## What Changes

- The import runs through the session actor, as the other history jobs do (`StoredJob::Import`). When the actor holds the ended or recovered session, it runs the import and loads the stored session again.
- A Replace of the created, running or paused session gives 409 `invalid_state` with the text "The session is active in Live. End the session, then replace it."
- The actor does not save an ended or recovered session again when it did not change and no rows wait for the writer.
- The identity digest of an import ignores `updated_utc`, as it ignores `discard_after_utc`. Both are library columns.
- The web client opens the conflict prompt only for the 409 code `conflict`. Other 409 answers show the error.
- Docs: `16` §7 (identity), `17` (import route).

Requirement ids: FR-DATA-005, NFR-PORT-005.

Out of scope:
- No change to the `.oosst` file format.
- No change to Copy: a copy has a new session id, so the actor does not hold it.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `data-storage`: FR-DATA-005 gets two scenarios (Replace of the held ended session stays; Replace of the active session is refused).

## Impact

- `crates/oosst-station/src/session_actor/mod.rs`, `sessions_api.rs`, `archive_api.rs`, `history/archive.rs`.
- `crates/oosst-station/tests/session_archive.rs`.
- `web/src/SessionImport.tsx` and its new test.
