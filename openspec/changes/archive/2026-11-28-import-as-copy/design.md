# Design

## Context

`history/archive.rs` `import_attached` attaches the file as `src` and copies its rows in one immediate transaction with deferred foreign keys:
1. `DEPENDENCIES` (shooter, equipment profile, target definition, calibration profile and versions) are inserted when missing. They keep their ids.
2. The session row, then `session_tables` (every table with a `session_id` column, parents first), then `GRANDCHILDREN` (`shot_metric` through `shot`, `stream_chunk` through `stream`).

Replace deletes `main.aim_sample` and `main.session` (cascade) first. All ids are UUID v7 text. These columns reference other session rows:

| Column | Points to |
|---|---|
| `*.session_id` | `session.id` |
| `shot.series_id`, `shot.episode_id`, `shot.sound_event_id` | `series`, `episode`, `sound_event` |
| `series.phase_id` | `phase` |
| `episode.shot_id`, `sound_event.shot_id`, `annotation.shot_id` | `shot` |
| `sound_event.snippet_attachment_id` | `attachment` |
| `shot_metric.shot_id` | `shot` |
| `stream_chunk.stream_id` | `stream` |

The natural unique keys (`shot(session_id, number)` and others) stay valid, because `session_id` changes for every row. Some JSON columns embed the session id: the `payload_json` of audit entries written by `exclusion.rs`, `kind.rs` and `recompute.rs`. `candidate_id` in `sound_event.detail_json` is an audio candidate id, not a row id.

## Goals / Non-Goals

**Goals:**
- A copy shares no row id with the source session.
- The copy is one transaction, like the other import paths.

**Non-Goals:**
- No change to the rows of the shared library tables.

## Decisions

1. **An id map in a temporary table.** Before the inserts, the import fills `temp.id_map(old TEXT PRIMARY KEY, new TEXT)` with a new UUID v7 for the session and for every `id` of the session tables of `src`. The station makes the UUIDs (the SQL has no UUID v7 function). Each insert of the copy path selects the mapped value for every column of the table above: `COALESCE((SELECT new FROM temp.id_map WHERE old = x), x)`. Alternative: read every row into Rust and write it back. Rejected: more code, and the chunk BLOBs would pass through memory without a need.

2. **One column list, two paths.** The replace and the new-session paths keep `INSERT … SELECT *`. The copy path builds its column list from `PRAGMA table_info` and maps the reference columns from one constant table (`ID_COLUMNS`) next to `GRANDCHILDREN`. A test fails when a table gets a column that ends in `_id` and is not in `ID_COLUMNS` or in a list of library references (`shooter_id`, `equipment_id`, `target_id`, `calibration_profile_id`, `calib_version_id`, `version_id`, `profile_id`). This keeps a later schema change from making a copy that points into the source session.

3. **JSON columns.** For `audit_entry.payload_json` and `session.snapshot_json` (the snapshot names its session), the copy path replaces a top-level `session_id` with the new id (`json_set`). A test copies a session and checks that no text column and no JSON column of the new rows contains any old id of the session.

4. **Audit entry and title.** The copy keeps the title of the source. The History list shows the start time next to the title, so the two sessions are distinct. The copy gets the audit entry `import_copy` with `{"source_id": <old id>}`, so a user can see where it came from. Alternative: add " (copy)" to the title. Rejected: the station stores no localised text.

5. **Answer.** `{"status": "copied", "id": <new id>}`. The client selects the new session in the History list.

## Risks / Trade-offs

- [A future table adds a reference column] → The `ID_COLUMNS` test of decision 2 fails.
- [V1 `aim_sample` rows have no cascade and use `seq` keys, not ids] → The copy maps only their `session_id`. A test copies a version-1 session.
- [Calibration versions are immutable (triggers)] → The copy does not write to `calibration_version`; it only adds missing ones, as the new-session path does.

## Migration Plan

No schema change. Rollback: an older build answers 400 to `on_conflict=copy`, and the older client does not send it.
