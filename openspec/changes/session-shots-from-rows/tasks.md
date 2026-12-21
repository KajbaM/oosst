# Tasks

The change has two pull requests in a stack. Pull request A (groups 1 and 2) changes no stored form: all reads and History jobs go through one read and one write function. Pull request B (groups 3 to 5) changes the stored form and the schema version.

## 1. Pull request A: tests first

- [x] 1.1 Write `nfr_rel_002_read_snapshot_equals_the_saved_snapshot` (`session_actor/tests_rows.rs`): after a full and a light write of a session with an undone, a deleted and an excluded shot and episodes, the stored snapshot, the session detail and the session list give the snapshot of the last full write, in the old form and in the new form (the session row changed by SQL to an empty shot list). Verify: the new form fails before 2.1 and passes after it.
- [x] 1.2 Write `fr_data_001_history_jobs_give_the_same_session_in_both_forms` (`history/correction.rs` tests): a correction, an exclusion, a recompute and a metadata edit give the same stored session in the old form and in the new form, and after the jobs each `shot.snapshot_json` equals its shot in the read. Verify: the new form fails before 2.3 ("Shot 12 not found") and passes after it.

## 2. Pull request A: one read and one write function

- [x] 2.1 New module `history/stored.rs` with `read` and `parse` (design D2, D6). Verify: 1.1 passes.
- [x] 2.2 Each reader of the design context list uses `stored::read` or `stored::parse`: `sessions`, `progress`, `session_detail` (and so `shot_with_control`), `Op::Snapshot`, `recover_interrupted`, `query.rs`, `correction.rs` (and so `exclusion.rs`, `kind.rs`, `delay.rs`, `recalibration.rs`), `recompute.rs` (two reads), `metadata.rs`. Verify: outside the tests, only `stored.rs` and the version-2 migration of `schema.rs` (old texts) parse a session text; the History tests pass.
- [x] 2.3 `stored::text` and `stored::sync_shots` (design D3): each write of a session text uses `text`; `correction.rs` and `rederive_positions` also write the shot rows before `rederive` reads them. In pull request A, `text` still gives the whole snapshot. Verify: 1.2 passes; the History and session actor tests pass (570).
- [x] 2.4 `CHANGELOG.md` line, `cargo xtask ci`, Windows clippy. Verify: all pass.

## 3. Pull request B: tests first

- [x] 3.1 Make the fixture `testdata/storage/history-v12.db` with the code of pull request A (schema 12): one ended session with 30 shots, a correction and an excluded shot; one recovered session; one running session; one session with a shot row removed by SQL (the case of design D5 step 2). Write how to make it again in the test comment. Verify: the file opens with schema 12 and the counts in the comment.
- [x] 3.2 Write `fr_data_001_migration_to_version_13_keeps_the_shots` (`history/tests.rs`): the scenario "The migration to version 13 keeps the shots"; compare the reads of the fixture before the migration (copy opened by the pull request A code path, stored as expected JSON in the test) and after. Verify: the test fails before 4.2 and passes after it.
- [x] 3.3 Extend `nfr_rel_002_actor_load_at_900_shots`: at 900 shots assert the scenario "A full write does not rewrite the shot list" (the session text at most 25 % of the snapshot JSON, the written shot rows only the changed shots, `read_snapshot` equal to the actor snapshot). Verify: the assert fails before 4.1 and passes after it.
- [x] 3.4 Write `fr_data_005_import_of_a_version_12_file` (archive tests): export a session of the fixture as a version-12 `.oosst` file, import it, and compare the session with the fixture read. Verify: the test passes after 4.2.

## 4. Pull request B: stored form and migration

- [x] 4.1 `rows::snapshot_json` and `write_snapshot` write the session text with an empty shot list (design D4); update the `debug_assert_eq!` of `save`. Verify: 3.3 passes; the History and session actor tests pass.
- [x] 4.2 `schema.rs`: version 13 and its migration (design D5), with the log of the skipped sessions. Verify: 3.2 and 3.4 pass; the existing migration tests from version 1 and 2 pass.
- [x] 4.3 Measure: the actor load test on the Linux host and on the Windows 11 VM (as installed), before (pull request A) and after. Record the write after a change p95, the checkpoint count and the largest checkpoint at 900 shots, the session text bytes and the read time of `read_snapshot` at 900 shots in `openspec/GAPS.md` ("Soak", Windows). Verify: the GAPS entry has the values.

## 5. Pull request B: documentation and verification

- [x] 5.1 docs/16 §1 (version history: 13) and §4.3 (`session.snapshot_json` without the shot list; the shot rows hold the shot texts), docs/15 ADR-024 (design D7), `CHANGELOG.md` (the compatibility note of the proposal). Verify: review.
- [x] 5.2 `openspec validate --all --strict`, `cargo xtask ci`, `cargo xtask web`, Windows clippy, and the e2e History tests (`npm --prefix web run e2e -- history`). Verify: all pass.
- [x] 5.3 Read the next Windows Nightly soak after the merge: the write after a change, the checkpoints and the drops. Record them in `openspec/GAPS.md`. Verify: the GAPS entry has the run id and the values. Result (2026-12-21): runs 50844393120, 50844412283 and 50844430683, see `openspec/GAPS.md`, "Soak".

## Workflow follow-up

- Archive this change with `/opsx:archive` after 5.3, and delete the archive folder in the same pull request.
- If the Windows soak still fails the latency check from commit stalls after this change, use (a1), the write outbox (`history-write-outbox`).
