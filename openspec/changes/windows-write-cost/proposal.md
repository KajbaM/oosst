# Proposal

## Why

On the Windows Nightly runner, the History writes grow from 7 ms to 250–330 ms during the 2 h soak. Light writes grow too, but a light write does not write `snapshot_json`. On Linux, the largest write is 18 ms with the same session. The actor waits for each commit, so a slow write can cause pipeline drops (`openspec/GAPS.md`, section "Soak", run 50675733201). The project owner chose to measure the cause first (option (a3), 2026-12-21).

The writer time of `history-write-timing` is one value for each op. It does not show which part of the op is slow:

- the SQL statements before the commit,
- the commit (the WAL write and the `fsync` of `synchronous=FULL`),
- the WAL checkpoint that SQLite starts in the commit when the WAL has 1000 pages or more.

## What Changes

This change measures only. It changes no behaviour, no soak check and no soak limit.

- The History writer splits the time of each save (full or light) into three phases: `statements`, `commit` and `checkpoint`. `history.write_phases_us` in `GET /api/v1/diagnostics` shows each phase as a windowed maximum, as `write_us` does.
- The writer replaces the automatic WAL checkpoint of SQLite with a WAL hook that does the same thing: a passive checkpoint when the WAL has 1000 pages or more. The hook times the checkpoint and records the WAL pages and the checkpointed pages. `history.checkpoints` shows the count, the last WAL pages and the last checkpointed pages.
- Each soak line also shows the phases, the checkpoint values, `history.size_bytes` and `history.wal_bytes` (these two exist already).
- The actor load test `nfr_rel_002_actor_load_at_900_shots` prints the phases at 100, 300, 600 and 900 shots. In a test build only, `OOSST_TEST_HISTORY_SYNCHRONOUS` sets the `synchronous` mode of the writer connection, so the load test can compare `FULL` and `NORMAL`.
- The Nightly job `soak-windows` runs the actor load test before the soak. It takes some minutes and gives the Windows write phases in each Nightly run.
- Measurements on the Windows 11 VM (`tools/vm/`): the load test with the virus scanner on, with a scanner exclusion of the test folder, and with `synchronous=NORMAL`. The values go to `openspec/GAPS.md`.
- Requirement ids: NFR-REL-002 (tests and diagnostics; the requirement text does not change), NFR-REL-001 (the WAL and `synchronous=FULL` settings do not change).

Out of scope:

- A fix of the slow writes: a write outbox (a1), no full `snapshot_json` rewrite (a2), a change of `synchronous` or of the checkpoint. The owner decides the fix after the measurement.
- A change of the soak checks, of the Windows drop check or of the Nightly runner.
- A scanner exclusion in the product or in the installer.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. No requirement lists the diagnostics fields. docs/17 §4.1 lists them, and this change updates that list. So `.openspec.yaml` has `skip_specs: true`.

## Impact

- `crates/oosst-station/src/history/mod.rs` (phases, WAL hook, test-only `synchronous`), `write_timing.rs` (phase kinds if needed), `crates/oosst-station/Cargo.toml` (`rusqlite` feature `hooks`).
- Tests: `session_actor/tests_flush.rs` (diagnostics test, load test print), `history/tests.rs` (checkpoint hook), `tests/soak.rs` (`latency_line`).
- `.github/workflows/nightly.yml` (load test step in `soak-windows`).
- Docs: docs/17 §4.1, docs/19 §2.7, `openspec/GAPS.md` ("Soak"), `CHANGELOG.md`.
