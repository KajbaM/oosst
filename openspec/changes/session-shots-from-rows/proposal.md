# Proposal

## Why

Each full History write rewrites the whole `session.snapshot_json`. At 480 shots the text is about 720 KB, and 84 % of it is the shot list. The same shot texts are in `shot.snapshot_json` already. So the WAL volume of a full write grows with the session, the WAL checkpoints come more often (10 in the first 100 shots, 166 from 600 to 900 shots), and on Windows each checkpoint can take more than 2 s. The actor waits for the commit, so the camera samples wait too, and the Windows Nightly soak gets pipeline drops (`openspec/GAPS.md`, "Soak", result of `windows-write-cost`). The project owner chose fix (a2) on 2026-12-21: a full write does not rewrite the whole `snapshot_json`.

## What Changes

- `session.snapshot_json` keeps the session snapshot without the shot list (`"shots":[]`). The shot rows (`shot.snapshot_json`, ordered by `number`) are the only stored copy of the shot texts. A full write writes only the shot rows that changed, as it does now, and the smaller session row.
- One read function gives the whole snapshot: the session row plus its shot rows. All readers of `session.snapshot_json` use it: the session list, the progress view, the session detail, the shot detail, the stored snapshot for the actor, crash recovery, recompute, correction, exclusion and metadata edits.
- One write function stores a whole snapshot in a transaction: the session row without the shots, and the changed shot rows. The History jobs that change shots (correction, recompute, exclusion) use it, so their shot rows stay equal to their snapshot. Today correction updates only the session row.
- A row with a non-empty shot list stays valid: the read function then uses that list (the form of schema 12 and older).
- Schema version 13: a migration moves each session to the new form. It writes each shot text of the session snapshot into its shot row, and then it empties the shot list of the session row. A session with a shot that has no shot row keeps its shot list. A session file (`.oosst`) of version 12 or older migrates on import, as now.
- The `snapshot_json_bytes` diagnostics value then gives the bytes of the session row without the shots.
- Requirement ids: NFR-REL-002 (new scenario: a full write does not grow with the shots), FR-DATA-001 (new scenario: the migration to version 13), NFR-DATA-001 (versioned schema), A9 and A12.

Out of scope:

- The episodes (10 % of the text at 480 shots) and the sound events (5 %, at most 200). They stay in `session.snapshot_json`. If the measurement after this change shows that they matter, a later change moves them to their rows.
- The write outbox (a1): the actor still waits for each commit.
- `synchronous`, the checkpoint threshold and the soak limits.
- The `state` message and the API answers: they do not change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-reliability`: NFR-REL-002 gets the scenario "A full write does not rewrite the shot list".
- `data-storage`: FR-DATA-001 gets the scenario "The migration to version 13 keeps the shots".

## Impact

- `crates/oosst-station/src/history/`: `mod.rs` (`save`, readers, `recover_interrupted`), `rows.rs` (`snapshot_json`), `schema.rs` (version 13), `correction.rs`, `exclusion.rs`, `recompute.rs`, `metadata.rs`, `query.rs`, a new module for the read and write functions.
- Tests: `history/tests.rs` (migration from the version-12 library, read equality), `session_actor/tests_rows.rs`, `session_actor/tests_flush.rs` (load test), archive tests (import of a version-12 file).
- A version-12 test fixture `testdata/storage/history-v12.db`.
- Compatibility: a station of version 0.8.x or older refuses a library or a `.oosst` file of version 13 ("Install a newer station", NFR-DATA-002). A hub (FR-HUB-007) of an older version cannot collect the sessions of a newer station.
- Docs: docs/16 §1 (version history) and §4.3 (`session.snapshot_json`), docs/15 (ADR-024), `openspec/GAPS.md`, `CHANGELOG.md`.
