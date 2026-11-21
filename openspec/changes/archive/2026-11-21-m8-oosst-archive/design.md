# Design

## Context

The library is one SQLite file with numbered migrations (`history/schema.rs`, `LATEST_VERSION`). Session child tables have a `session_id` column with `ON DELETE CASCADE`; `shot_metric` hangs on `shot.id` and `stream_chunk` on `stream.id`. `session` has `shooter_id`, `equipment_id`, `calibration_profile_id` and `target_id`. Writes go through the writer thread; reads use read-only connections.

## Decisions

1. **Export.** A blocking job creates an empty file in a temporary folder, runs the migrations to `LATEST_VERSION`, then `ATTACH`es it to a read connection of the library and copies with `INSERT INTO x.<table> SELECT * FROM main.<table> WHERE …`: `session` by id; each table with a `session_id` column (found with `pragma_table_info`, so a later table is not forgotten); `shot_metric` by the shot ids; `stream_chunk` by the stream ids; `shooter`, `equipment_profile`, `calibration_profile`, `calibration_version` and `calibration_event` by the ids of the session; `target_definition` by the target id. The answer is the file with `Content-Disposition: attachment; filename="<title>.oosst"`.
2. **Import checks.** The body is written to a temporary file and opened read-only: `application_id` must be OOSST, `user_version` ≤ `LATEST_VERSION` (an older file is migrated in its temporary copy), and the file must have exactly one row in `session`. A refused file gives 400 `invalid_args`.
3. **Identity.** Two sessions are the same when the `session` row (without the library-only columns `discard_after_utc`) and the counts and the content hash of the child rows are equal. The hash is SHA-256 over the rows in primary-key order.
4. **Transaction.** The writer thread runs the import: `ATTACH` the file, `BEGIN IMMEDIATE`, delete the stored session (replace only), insert the dependencies with `INSERT OR IGNORE`, insert the session and its child rows, `COMMIT`. An error rolls back.
5. **Prompt.** 409 `conflict` has `details` `{id, stored: {title, started_utc}, file: {title, started_utc}}`. The History view shows both and offers Replace or Cancel.
6. **Access.** Export: R. Import: O (it can replace data), like the History delete.

## Risks / Trade-offs

- Large sessions make large files. The export reads the finished file into memory before it sends it, and the import body limit is 1 GiB. A streamed answer can come later if sessions grow.
