# Design

## Context

See proposal.md for the motivation.

- `HistoryStore::open` (`history/mod.rs`) opens one writer connection with `journal_mode=WAL`, `synchronous=FULL` and `foreign_keys=ON`. The writer thread keeps this connection until `close`. No code opens the writer connection again. The project does not set `wal_autocheckpoint`, so SQLite uses its default: after a commit, a passive checkpoint when the WAL has 1000 pages or more.
- `save` and `save_light` each run one transaction. `save_light` writes the aim and stream chunks and one small `UPDATE`. `save` also writes `snapshot_json` (about 1 MB at 480 shots) and the shot rows.
- The writer thread times each op with `Instant` and records it in `HistoryStats.write` (`write_timing::WindowMax`).
- Each read of the store (`HistoryStore::reader`) opens its own read-only connection. A read transaction that is open during a checkpoint stops the checkpoint at its snapshot, so the WAL cannot restart from the beginning.
- `HistoryStore::diagnostics` already shows `size_bytes` (the library file) and `wal_bytes` (the `-wal` file).
- The actor load test `nfr_rel_002_actor_load_at_900_shots` (`session_actor/tests_flush.rs`) runs the actor and the real History writer without real time. It does about 7200 writes up to 900 shots in some minutes. It has no concurrent readers.

## Goals / Non-Goals

**Goals:**

- Show which phase of a write is slow on Windows: the statements, the commit or the checkpoint.
- Show if the WAL grows (checkpoints that cannot checkpoint all pages).
- Get the Windows values in each Nightly run, and get A/B values on the Windows 11 VM in less than one hour.

**Non-Goals:**

- No change of the write behaviour, of `synchronous`, of the checkpoint threshold or of the soak limits.
- VM times are not valid for NFR-LAT or NFR-PERF (`tools/vm/README.md`). The VM runs compare variants on the same VM only.

## Decisions

### D1: Three phases from two `Instant` values

`save` and `save_light` take `Instant::now()` before `transaction.commit()`. The writer thread already has the start and the end of the op. So:

- `statements` = start of the op to the start of the commit (this includes the `snapshot_json` text and the row compare),
- `commit` = the commit call minus the checkpoint time of D2,
- `checkpoint` = the time of the checkpoint in the WAL hook (0 when the commit did not start one).

The phases go to three new `WindowMax` values in `HistoryStats` (`write_phases_us.statements`, `.commit`, `.checkpoint`), with the kinds `save` and `save_light`. Ops other than saves record no phases.

Alternative: a SQLite profile or trace callback for each statement. Rejected: it shows statements, not the `fsync` and the checkpoint, and it costs time on each statement.

### D2: A WAL hook that does what the automatic checkpoint does

`sqlite3_wal_hook` replaces the automatic checkpoint. The new hook does the same thing as the default hook of SQLite: when the WAL has 1000 pages or more after a commit, it runs a passive checkpoint (`Wal::checkpoint_v2(CheckpointMode::PASSIVE)`). It times the checkpoint and records:

- `checkpoints.count`,
- `checkpoints.last_wal_pages`: the WAL pages before the last checkpoint,
- `checkpoints.last_checkpointed_pages`: the pages that the last checkpoint wrote to the library file,
- `checkpoints.wal_pages`: the WAL pages after the last commit (from the hook argument).

If `last_checkpointed_pages` stays smaller than `last_wal_pages`, a reader stops the checkpoints and the WAL grows. `wal_bytes` shows it too.

This needs the `rusqlite` feature `hooks`. The hook is installed after `schema::migrate`, and a test checks that no code sets `wal_autocheckpoint` later (the pragma replaces the hook).

Alternative: `PRAGMA wal_autocheckpoint=0` and an explicit checkpoint after each commit. Rejected: it changes when the checkpoint runs. Alternative: time the commit only. Rejected: it cannot tell the `fsync` from the checkpoint.

### D3: `synchronous` from an environment variable in test builds only

`#[cfg(test)]`: `HistoryStore::open` reads `OOSST_TEST_HISTORY_SYNCHRONOUS` (`FULL` or `NORMAL`, other values refused). The release station always uses `FULL` (NFR-REL-001). Only the actor load test, a unit test of the binary, can use it.

Alternative: a station setting. Rejected: it shows a setting for a measurement, and A3 does not allow a second default.

### D4: Load test first, soak second

The actor load test gives the write growth in minutes, so the VM A/B runs and the Nightly step use it. It prints, at 100, 300, 600 and 900 shots: the p50 and the largest value of each phase for full and light writes, the checkpoint values, `size_bytes` and `wal_bytes`. The 2 h soak shows the same values in its lines, with real readers.

### D5: Nightly step before the soak

`soak-windows` runs `cargo test --release -p oosst-station --bin oosst-station nfr_rel_002_actor_load_at_900_shots -- --ignored --nocapture` before the soak, with `if: ${{ !cancelled() }}` on the soak, so a failure of one does not hide the other. The load test asserts the limits of `shot-work-flat` at 900 shots (shot p50 ≤ 2 ms, write after a change p50 ≤ 15 ms). A failure on Windows is a result, not a reason to change the limits.

### D6: VM A/B runs

On the Windows 11 VM, one release build, three runs of the load test, one after the other:

1. As installed (scanner real-time protection on).
2. With a scanner exclusion of the test folder (`Add-MpPreference -ExclusionPath`), removed after the run.
3. With `OOSST_TEST_HISTORY_SYNCHRONOUS=NORMAL`.

Then one soak of 30 min (`OOSST_SOAK_SECONDS=1800`, `OOSST_SOAK_FPS=100`) as installed, for the phases with readers. The values go to `openspec/GAPS.md`.

## Risks / Trade-offs

- [The hook differs from the default hook of SQLite] → a test writes more than 1000 pages and checks that a checkpoint ran and that the WAL restarts (the WAL pages after the next commit are fewer than 1000).
- [A `wal_autocheckpoint` pragma later replaces the hook] → a test checks that the source of `history/` has no `wal_autocheckpoint`.
- [The VM is not the runner: other disk, other scanner state] → the Nightly step gives the runner values; the VM gives only the A/B comparison.
- [The load test fails its limits on Windows and the Nightly job stays red] → the job is red now; the step gives values that the soak does not give.
