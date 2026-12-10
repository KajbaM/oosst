# Proposal: shot-work-flat

## Why

The 2 h soak fails the p95 drift check of NFR-REL-002 with each allocator and each runtime worker count (2026-12-10, `openspec/GAPS.md`, "Soak"). The aim latency p95 goes from about 6.7 ms to 8.1 to 11.0 ms (1.24 to 1.61 times). The limit is 1.1 times. For the user, this means that the station gets slower during a long training session.

The aim latency is the time from the frame time to the `aim` emission of the session actor (`record_latency`, `session_actor/simulator.rs`). Each camera sample is a command of the actor. So each stop of the actor delays the samples in its command queue. The actor load test (`nfr_rel_002_actor_load_at_900_shots`) shows actor work that grows with the number of shots (p50, release build):

| Shots | Shot | Write after a change | `publish_state` |
|---|---|---|---|
| 100 | 1.85 ms | 2.19 ms | 0.18 ms |
| 900 | 28.12 ms | 13.63 ms | 1.09 ms |

A code reading on 2026-12-10 found these causes:

- **The metrics patch runs for all shots.** After each shot, `patch_mpi_metrics` (`session_actor/shots.rs`) runs the centre analyzers again on the kept samples of every shot, because the new shot moves the MPI. At 900 shots this is 900 analyzer runs for each new shot.
- **`sync_snapshot` copies the engine 26 times.** `available_actions` (`session_actor/lifecycle.rs`) clones the whole engine, with all its shots, once for each of 13 commands to test them, and `apply_mut` clones it again. `sync_snapshot` runs at each `publish_state` (each second) and at each full write. `session::summary` also goes through all shots each time.
- **Each full write formats every shot row.** The writer formats one row text for each shot and each episode to compare it with its row cache (`history/rows.rs`), also when only one shot changed. The actor waits for the writer.
- **Each full write copies the snapshot and the engine.** `commit_history` (`session_actor/mod.rs`) makes one snapshot copy (since `actor-flush-load`) and one engine copy for the rollback state.

The measurement does not yet show which part of the latency drift each cause makes. It also does not measure the work for each camera sample, which runs 250 times each second. So this change measures first, as `actor-flush-load` did.

**Update 2026-12-10 (after task group 1).** The measurement found the main cause of the drift outside these steps: the input loop asked the actor each 20 ms for a copy of the whole snapshot. The change `input-view` removes that request, and a 1 h soak with it passes the drift check (p95 1.02 ×). The work for each camera sample is flat (0.4 µs). So this change no longer fixes the drift. It keeps its other goal: the shot, write and `publish_state` steps of the actor do not grow with the session (the NFR-REL-002 scenario). A shot of 28 ms and a write of 13.6 ms at 900 shots still delay the camera samples behind them, and the 1 h soak with `input-view` still shows a small trend that correlates with the shot count. The task notes have the numbers.

## What Changes

- **Measurement first.** The actor load test also measures the actor work for each camera sample and the time of `sync_snapshot` and its parts (`available_actions`, `session::summary`). The soak diagnostics split the aim latency into its stages: frame time to the end of vision, vision to the actor, and the time in the actor. The design selects the fixes from these numbers.
- **Flat actor work.** The fixes make the actor work for each shot, each write and each `publish_state` independent of the session length, with the same results. Candidates (design D2 to D6):
  - the metrics patch only for the shots whose values change, or off the actor;
  - `available_actions` without a copy of the whole engine;
  - `session::summary` updated for each change, not computed from all shots;
  - the shot and episode rows of a full write only for the changed ones;
  - the compact kept samples (moved here from `actor-flush-load` task group 4).
- **Same results.** Shots, scores, metric values, the stored rows and the published messages stay the same, bit for bit (A2, A9, A15). Tests compare the old and the new paths.
- **Spec:** NFR-REL-002 gets a scenario for flat actor work: at 900 shots the actor work for each shot, each write and each `publish_state` is at most 2 times the work at 100 shots.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-reliability`: NFR-REL-002 (two-hour soak without degradation) gets the scenario "Actor work does not grow with the session", checked by the actor load test.

Requirement ids: NFR-REL-002 (modified), NFR-LAT-001 (the latency that the fixes keep flat), FR-SHOT-006 and FR-MET-002 (the metrics patch, unchanged values), FR-DATA-002 (the full write, unchanged rows), FR-NET-010 (the `state` message, unchanged content).

## Impact

- Station: `session_actor/shots.rs` (`patch_mpi_metrics`, `shot_points`), `session_actor/lifecycle.rs` (`sync_snapshot`, `available_actions`), `session_actor/mod.rs` (`commit_history`, `Saved`), `history/rows.rs` (row compare), `session_actor/simulator.rs` and `perf.rs` (latency stages).
- Core: possibly `session::summary` with an incremental form, a cheap test of the allowed commands, and a compact sample type for the centre analyzers (A2: one implementation, in the core).
- Tests: the actor load test with the new parts, bit-equal tests for each fix, the soak (`nfr_rel_002_*`), the existing metric, storage and session tests.
- Docs: docs/19 §2.7 (the actor load test), `openspec/GAPS.md` ("Soak").
- `actor-flush-load`: its task group 4 moves to this change. That change can then be archived.

## Out of scope

- The allocator choice. It needs an ADR in docs/15. The project owner wants a comparison on speed, not only memory: do it after this change, with the same measurements.
- The Nightly runner. The 4-vCPU runner spends about 1.5 vCPU on the simulated camera, so its drop and drift checks fail from the test load. The project owner decides about the runner separately.
- A change of the stored data, of its schema (A12) or of the protocol (docs/17).
- Vision time per frame (NFR-PERF-002).
