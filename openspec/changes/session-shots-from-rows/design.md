# Design

## Context

See proposal.md for the motivation.

- `save` (`history/mod.rs`) writes, in one transaction, the session row (`session.snapshot_json` = the whole `Snapshot` as JSON) and the rows of `rows::sync`: series, shots, episodes, sound events, audit. `rows::snapshot_json` builds the session text from the cached shot texts (`shot-work-flat` task 4.1). `upsert_shot` writes a shot row only when its text changed, and `shot.snapshot_json` is the same shot text.
- At 480 shots in the actor load test, the snapshot JSON is 721 KB: `shots` 605 KB, `episodes` 71 KB, `sound_events` 35 KB (at most 200 events), `summary` 9 KB, all other fields less than 1 KB.
- No code removes a shot from a snapshot. A deleted or excluded shot stays in the list with its status. Shot numbers are unique in a session (`UNIQUE(session_id, number)`).
- These readers parse `session.snapshot_json` into a `Snapshot`: `HistoryStore::sessions`, `progress`, `session_detail`, `shot_with_control`, `stored_snapshot` (the `StoredSnapshot` op), `recover_interrupted`, `query.rs`, `correction.rs`, `exclusion.rs`, `recompute.rs` (two), `metadata.rs`. `removal.rs` reads only `$.status` with `json_extract`. The migrations of `schema.rs` read old texts only.
- `exclusion.rs` and `recompute.rs` call `rows::sync` after they change the snapshot. `correction.rs` and `metadata.rs` write only the session row.
- `archive.rs` exports a session as a SQLite file with the session row and its rows. `check_file` migrates an imported file to the latest version. `JSON_SESSION_ID` rewrites `$.session_id` of `session.snapshot_json` on a copy.

## Goals / Non-Goals

**Goals:**

- The WAL volume of a full write does not grow with the shot count.
- One stored copy of each shot text.
- Each read gives the same `Snapshot` as before (same JSON text).

**Non-Goals:**

- The episodes and the sound events stay in the session row (see proposal, out of scope).
- No change of the actor, of the write timing, of the API answers or of the `state` message.

## Decisions

### D1: The session row keeps the same JSON shape with an empty shot list

`session.snapshot_json` stays a `Snapshot` JSON text, with `"shots":[]`. So `json_extract(snapshot_json,'$.status')` and the other paths still work, and the session-id rewrite of `archive.rs` does not change.

Alternatives: a new column `snapshot_rest_json`, or a new table for the snapshot parts. Rejected: each SQL path and the archive code must change, and the old column stays for old files anyway.

### D2: One read function for a stored snapshot

A new module `history/stored.rs` has `read(connection, id) -> Result<Option<Snapshot>, String>` and `parse(connection, id, text)`, for the readers that read the text together with other columns:

1. Parse `session.snapshot_json`.
2. If its shot list is empty, read `SELECT snapshot_json FROM shot WHERE session_id=?1`, parse each text as `ShotView`, sort the shots by `(t_us, number)`, and set the list. The actor keeps the shots in this order: a late or promoted shot goes in at its time, so the list is not in number order (found in pull request B by the live metrics tests with a promoted shot).
3. If its shot list is not empty (schema 12 or older, or a session that the migration skipped), use it as it is (D6).

Each reader of the context list calls one of them. A `Transaction` is a `Connection`, so the History jobs use them in their transaction.

### D3: One text function and one shot write for the History jobs

`stored.rs` has `text(&Snapshot)`, the stored session text (D4), and `sync_shots(transaction, id, &Snapshot)`, which writes the shot rows with `rows::sync`. Each write of `session.snapshot_json` uses `text`. `exclusion::save` and `rederive` call `rows::sync` already. `correction.rs` and `rederive_positions` change shots and then call `rederive`, which reads the session again in the same transaction, so they call `sync_shots` after their write. `metadata.rs` and `recover_interrupted` do not change shots.

Alternative: one function that writes the session row and the shot rows. Rejected: each job writes other session columns in its own `UPDATE` (summary, title, status), so one function needs all their columns.

### D4: The full save writes the session row without the shots

`rows::snapshot_json` returns the text of the snapshot with an empty shot list. When the shots are not in the order of D2 (`rows::shots_in_read_order`), the text keeps the shot list, so no write loses the order (D6). It keeps the shot text cache for `upsert_shot`. `snapshot_json_bytes` then gives the bytes of this text. The `debug_assert_eq!` of `save` compares with the JSON of the snapshot with an empty shot list.

### D5: Migration to version 13

In one transaction, after the pre-migration backup (existing code):

1. For each session row with a non-empty shot list: for each shot, `UPDATE shot SET snapshot_json=<shot text of the session> WHERE session_id=? AND number=?`. The session text is the reference copy: in schema 12 the jobs wrote it first.
2. If each shot has a row and the shots are in the order of D2, set the session text to the same snapshot with an empty shot list. Else keep the session text and log the session (A10).
3. `user_version` = 13 and a `schema_migration` row.

The shot text comes from `serde_json::to_string(&ShotView)`, the same function as `upsert_shot`, so the read of D2 gives the same JSON text as before.

### D6: A non-empty shot list stays valid

The read function accepts both forms. So the migration can skip a session, and a file that a test writes in the old form still reads. No code writes the old form after version 13.

### D7: ADR-024

docs/15 gets ADR-024 "One stored copy of each shot": the shot rows are the stored shot texts, and the session row has no shot list. It records the reason (write volume and checkpoints, `windows-write-cost`), the options of D1 and the compatibility cost (older stations refuse version 13).

## Risks / Trade-offs

- [A read of a big session costs one more query and N shot parses] → the readers parsed the same texts before, inside the session text. A test compares the read time at 900 shots before and after (task 4.3).
- [A shot row and the session differ after a job] → D3 puts all writes of a snapshot in one function, and a test runs each job and compares `read_snapshot` with the job result.
- [Older stations and hubs refuse version-13 libraries and files] → this is the rule of NFR-DATA-002. `CHANGELOG.md` and the release notes say it. A downgrade needs the pre-migration backup.
- [The migration of a big library takes time at the first start] → the migration test measures a library with one 900-shot session, and the release notes give the time.
- [The episodes still grow the session row (about 140 KB at 900 shots)] → the load test shows the rest size and the checkpoints; the GAPS entry says if a later change is necessary.
