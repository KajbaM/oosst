# Proposal

## Why

The project owner decided Q-DATA-12 on 2026-11-27 (`oosst-spec/docs/21`): the `.oosst` import conflict prompt offers Replace, Copy or Cancel. Now it offers Replace or Cancel only. A user who gets back a changed copy of a session (for example after a coach annotated it) must lose one of the two versions.

## What Changes

- `POST /api/v1/history/import` accepts `on_conflict=copy`. The station imports the session of the file as a new session: a new session id and new ids for every row of the session. References between the rows follow the new ids. The answer is `{"status": "copied", "id": <new id>}`.
- The stored session does not change.
- The new session gets an audit entry `import_copy` with the id of the source session.
- Shared library rows (shooter, equipment profile, calibration profile and versions, custom target) keep their ids. The import adds them only when the library does not have them, as for a new session.
- The History conflict dialog gets a "Copy" button between "Replace" and "Cancel" (i18n key `sessionImport.copy`).
- An `on_conflict` value other than `replace` or `copy` stays 400 `invalid_args`.
- Docs: `16` §7, `17` (import route), `13` (History import text), `21` Q-DATA-12 (status Closed).

Requirement ids: FR-DATA-005, NFR-PORT-005 (the `.oosst` file format does not change).

Out of scope:
- No change to the `.oosst` file format or the export.
- No "duplicate session" command inside the library.
- No copy when the session is identical. An identical file still changes nothing.
- No change to the session seed rule. The copy keeps the stored seed, so a replay of the copy gives the same random durations (`21` Q-MOD-12, still open).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `data-storage`: FR-DATA-005 adds the Copy choice, the "Import as copy" scenario and the "Invalid conflict choice" scenario.

## Impact

- `crates/oosst-station/src/archive_api.rs` (`ImportQuery`, answer), `crates/oosst-station/src/history/archive.rs` (`import_attached`), `history/mod.rs` (`Op::Import` argument).
- `crates/oosst-station/tests/session_archive.rs`.
- `web/src/SessionImport.tsx`, `web/src/i18n.ts`, `web/e2e/sessionExport.spec.ts`.
- `oosst-spec/docs/13`, `16`, `17`, `21`.
