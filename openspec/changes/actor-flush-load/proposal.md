# Proposal: actor-flush-load

## Why

The 2 h soak still fails NFR-REL-002 after `state-recent-shots` (2026-12-07, `openspec/GAPS.md`, "Soak"):

- The resident memory grows by 107 MB after the 600 s warm-up. The limit is 50 MB.
- The aim latency p95 goes from 6.72 ms to 10.82 ms (1.61 times). The limit is 1.1 times.

A code reading on 2026-12-08 found work and copies in the session actor that grow with the session:

- **Each periodic flush costs O(session).** About every second, `commit_history` (`session_actor/mod.rs`) clones the full `Snapshot` two times and clones the engine. The writer then serializes the full snapshot (about 1.7 MB of JSON at 900 shots), writes it again into `session.snapshot_json`, and formats one row text for each shot and each episode to compare it with its row cache (`history/rows.rs`). The station does this also when nothing changed. The actor waits for the writer during this time.
- **The aim latency includes this wait.** Each camera sample is a command of the actor. While the actor waits for the writer, the samples wait in the command queue. A wait that grows with the session is a probable cause of the p95 drift.
- **The large flush allocations change their size each second.** This is the allocation pattern that fragments the glibc heap. Fragmentation was the largest part of the memory growth on 2026-12-03.
- **The kept samples of each shot are most of the live heap growth.** The actor keeps W[−C, 0] plus 0.5 s of samples for each shot (`shot_points`) for the metrics patch. At C = 1 s and 250 fps, this is 375 `TracePoint` values of 40 bytes, about 15 kB for each shot, or about 13.5 MB at 900 shots. The measured live heap growth was about 20 kB for each shot.

The allocator comparison (mimalloc, glibc with `MALLOC_ARENA_MAX=2`, jemalloc; started 2026-12-08) can reduce the fragmentation. It cannot remove the live heap growth or the wait of the actor. This change removes the causes in the actor. The allocator decision is a separate ADR.

## What Changes

- **Measurement first.** An actor-level measurement at 900 shots and 250 Hz camera samples gives the time of each part of the actor work (commit, `publish_state`, metrics patch) and the heap bytes of each part (snapshot, engine, saved copies, row cache, kept samples). The design selects the fixes from these numbers. The measurement stays as an ignored test.
- **Light periodic flush.** When the session state did not change, the periodic flush writes only the new stream chunk rows, the snippets, the calibration events, `duration_us` and `updated_utc`. It does not clone the snapshot, it does not write `snapshot_json`, and it does not compare the shot and episode rows. The actor writes the full snapshot when the state changed, and at least every 10 flushes, so a recovered session is at most about 10 s old in its other snapshot fields.
- **One snapshot copy for each commit.** The commit request and the rollback copy of the actor share one `Arc<Snapshot>`.
- **Smaller kept samples, same values.** The actor keeps only the sample fields that the centre analyzers read. The metrics patch gives the same values as before, bit for bit (A9, A15).
- **Spec:** FR-DATA-002 gets scenarios for the light flush and for the age of a recovered snapshot. docs/16 §5 (crash safety) describes the two flush kinds.
- **No change of stored data.** The schema of the library does not change (A12).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `data-storage`: FR-DATA-002 (continuous persistence) gets the light periodic flush and a bound for the age of the snapshot of a recovered session.

The change does not modify NFR-REL-002 or NFR-LAT-001. Its goal is that the soak passes their checks.

## Impact

- Station: `session_actor/mod.rs` (`commit_history`, the flush condition in the actor loop, `Saved`), `history/mod.rs` (`SaveRequest`, `save`, a new light save), `history/rows.rs` (no row compare in the light save), `session_actor/shots.rs` (`shot_points` and the metrics patch).
- Core: possibly a compact sample type for the centre analyzers in `oosst-core::metrics`, if the measurement shows that the kept samples are a large part.
- Tests: the actor-level measurement (ignored), tests for the light flush and the recovered snapshot (`fr_data_002_*`), a test that the metrics patch values do not change, the crash test (`crash_recovery.rs`), and the 2 h soak (`nfr_rel_002_*`).
- Docs: docs/16 §5, docs/19 §2.7 if the soak notes change, `openspec/GAPS.md` ("Soak").

## Out of scope

- The allocator choice. It needs an ADR in docs/15 and the measurements of 2026-12-08.
- A bound of `episodes` and `sound_events` in `state` (a protocol change of docs/17). A later change can do this if the soak still fails after this change.
- A flush that the actor does not wait for. It needs a review of NFR-REL-001 (nothing is published before its commit). A later change can do this if the p95 drift stays.
- A change of the NFR-REL-002 limits or of the soak test.
- The bench `track_detection` budget of the Nightly run.
