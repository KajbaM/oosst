# Design: shot-work-flat

## Context

See proposal.md, "Why", for the problem and the measured actor work.

Current state of the code (`main` at `034b856`):

- The session actor (`session_actor/mod.rs`) handles each camera sample as a command and measures the aim latency from the frame time to its `aim` emission (`record_latency`). The latency window is the last 5 s (`perf::LatencyWindow`). At 250 fps the p95 is the 63rd largest of about 1250 samples. So a stop of the actor that recurs often, or work for each sample that grows, moves the p95. One rare stop does not.
- After each shot, `create_shot` calls `patch_mpi_metrics`. It computes the centres of all shots once (linear since 2026-12-02), and then runs `center_metrics` on the kept samples (`shot_points`) of every shot. The kept samples are W[−C, 0] plus 0.5 s, about 375 samples of 40 bytes for each shot at C = 1 s and 250 fps.
- `sync_snapshot` (`session_actor/lifecycle.rs`) runs at each `publish_state` (each second when something changed) and at each full write. It calls `session::summary` (all shots), and `available_actions`, which clones the engine once for each of 9 commands to test `apply_mut`.
- `commit_history` waits for the writer. The writer serializes `snapshot_json` with all shots, and formats one row text for each shot and episode to compare it with its row cache (`history/rows.rs`). Since `actor-flush-load`, a periodic write without a change is light, so the full write runs only after a change: after each shot, each completed follow-through and each episode change.
- The engine `SessionState.shots` is a `Vec<Shot>` in the core, and `Snapshot.shots` is a `Vec<ShotView>` in the station.

## Goals / Non-Goals

**Goals:**

- Each step of the actor work (a camera sample, a shot, a write, `publish_state`) takes about the same time at 900 shots as at 100 shots (the NFR-REL-002 scenario: at most 2 ×).
- Not a goal since 2026-12-10: the fix of the soak drift. `input-view` fixes its main cause (proposal, "Update").
- Numbers before and after each fix, from the same measurement.
- The same results: shots, scores, metric values, stored rows and published messages, bit for bit.

**Non-Goals:**

- A change of the stored data or its schema (A12), or of the WebSocket protocol (docs/17).
- Fixes that D1 does not show as necessary. Each fix of D2 to D7 is done only if D1 shows its part as 10 % or more of a step at 900 shots, or of the aim latency drift.

## Decisions

### D1. Measure first: actor steps, their parts, and the latency stages

The actor load test (`nfr_rel_002_actor_load_at_900_shots`, `session_actor/tests_flush.rs`) also measures:

- the actor work for each camera sample (p50 and p99), at each shot count;
- the parts of `sync_snapshot`: `session::summary`, `available_actions`, the episode sync;
- the parts of a shot: scoring and engine, `patch_mpi_metrics`;
- the parts of a full write: `sync_snapshot`, the snapshot copy, the engine copy, the wait for the writer, and in the writer the `snapshot_json` text and the row compare.

The soak must show which stage of the aim latency grows. Each camera sample gets two more instants: the end of vision, and the arrival in the actor. The actor keeps the p95 of the three stages (frame to vision end, vision end to actor, actor arrival to emission) in its latency window. `GET /api/v1/diagnostics` shows them as `session.aim_latency_stages_ms`, an additive field (docs/17 §diagnostics), and the soak prints them at the start and the end.

Alternative: a profiler run of the soak (`perf`). It shows CPU time, not waits in the command queue. Rejected as the main measurement; use it only if D1 leaves the cause open.

### D2. Metrics patch off the hot path

Only the centre values (`p10a0`, `p10a5`, `da_mm`) of the patch change with the MPI. Two steps, in this order, each one only if D1 shows the patch as large:

1. Skip the shots whose centres did not change. The actor keeps the last centres of each shot and runs `center_metrics` only for a shot with new centres. With a 10a0 centre for each series, a new shot changes the centres of its series only. The key of a shot has only the centre parts that the analyzers read: the core rule `ShotCenters::read_by` (A2). With `ten_a_center` = `aap` and `da_mode` other than `mpi_to_shot`, no centre is read. With the default `mpi_session`, each valid shot changes the centres of all shots, so step 1 does not help there.
2. If step 1 is not enough (the session MPI moves the centres of all shots), compute the patch in the blocking pool of the runtime. The actor sends an immutable input: the centres, the shot data and `Arc` references to the kept samples. The result comes back to the actor loop (a `select!` branch over the task handle, as the metrics job of `live-metrics-consistency`), with the `shots_revision` of its input. The actor applies it only when the revision is the same, else it starts a new patch. Only the actor changes the session state (A5).

The `shot.metrics_patch` message then can come later than the shot, by the patch time. docs/17 §3.6 now says this.

The patch values are derived (A9). The actor does not start an immediate full write for them: they make the next periodic write full, within `storage.stream_flush_ms` (docs/16 §5). An immediate write would add a second full write for each shot.

Alternative: run the patch once each second for all new shots together. This makes the cost smaller but not flat. Rejected as the only fix.

### D3. Allowed commands without a copy of the engine

The core gets one check for each lifecycle command, which `apply_mut` also uses (A2: one implementation of the session rules). `SessionState::allows(&self, &EngineCommand) -> bool` runs the check only. `available_actions` calls it, not `apply_mut` on a clone. Today `available_actions` makes 26 engine copies: one for each of 13 commands, and one more in `apply_mut`. A property test compares `allows` with `apply_mut(..).is_ok()` on a clone for random states and all commands.

Alternative: compute `available_actions` only when the engine changed. This still copies the engine 9 times for each shot. Keep it as an addition, not as the fix.

### D4. Summary only after an engine change (not necessary: task 1.1)

`sync_snapshot` computes `session::summary` only when the engine changed since the last computation (a revision counter of the actor). If D1 shows the summary as large also for each shot, the core gets an incremental summary for each series, and the session totals come from the series totals. A test compares the incremental summary with `session::summary` after each event of recorded sessions.

### D5. Rows of changed shots only

The actor sends the ids of the changed shots and episodes with each full write. The writer formats and compares only these rows. A full rewrite of all rows stays for the first write of a session, after a correction plan, and after a recovery. A test compares the stored rows of a session with and without this rule.

Implemented differently (task 3.6): with D6, the row cache of the writer keeps the last `Arc` of each shot row. A changed shot has a new pointer (`Arc::make_mut` while the cache holds the old record), so the writer finds the changed shot rows without a list from the actor. A forgotten mark in the actor cannot lose a change. Episodes, sound events and series still use the hash compare.

### D6. A cheap snapshot copy

If D1 shows the snapshot copy of a full write as large, `Snapshot.shots` becomes `Vec<Arc<ShotView>>` (`Arc::make_mut` for a change). A copy of the snapshot then copies pointers. The JSON of the snapshot does not change (serde `rc`). The engine copy of the rollback state gets the same treatment in the core only if D1 shows it as large.

### D7. Compact kept samples

This is design D4 of `actor-flush-load` (task group 4), moved to this change: the actor keeps only the sample fields that the centre analyzers read, with the time as an `i32` offset from the shot time and x, y as `f64`. The patch values do not change. The implementation checks if the 0.5 s margin before W[−C, 0] is necessary. Smaller samples also make D2 faster, because the patch reads less memory. Result (task 3.5): the margin is necessary, and the patch is not faster, because the blocking pool expands the compact samples before the analyzers read them.

### D8. A full write that the actor does not wait for (only if D1 to D7 are not enough)

If the wait for the writer is still large after D5 and D6, the actor does not wait for a full write that has no new shot (a completed follow-through, an episode change, a metrics patch). It waits for the result of the previous write before it sends the next one, so at most one write is open. A write with a new shot stays a write that the actor waits for, because NFR-REL-001 requires the commit of the shot before `shot.created`. A failed write still stops the session and rolls back to the last stored state, at most one write later than today. NFR-REL-001 allows the loss of at most 1 s of trace, so the open write must not hold trace samples older than 1 s. This is an architecture change: it gets ADR-023 in docs/15.

## Risks / Trade-offs

- [A fix changes a result in the last digit] → Each fix has a bit-equal test against the old path (A15). The final check compares the live metric values with a recompute of the stored session.
- [D2 step 2 sends the patch later] → The UI applies a `shot.metrics_patch` at any time (`web/src/liveShots.ts`). The revision check keeps it consistent with the shot list.
- [D5 misses a changed row] → The changed ids come from the same place that sends `shot.updated` and the episode changes. The test compares the stored rows with a full write after each step of a session with corrections, promotions and deletes.
- [D8 hides a write error for one write] → The actor learns of the error at the next write, at most about 1 s later. Shots stay committed before `shot.created`, and the trace loss stays at most 1 s (NFR-REL-001). The crash test (`crash_recovery.rs`) runs with D8.
- [The load test and the soak disagree] → The soak is the acceptance check. D1 gives the reasons.
- [The Nightly runner cannot pass the drift check] → The acceptance soak runs on the idle development host, as for `actor-flush-load`. The runner is a separate owner decision.

## Migration Plan

No data migration. Each fix is one pull request, in a stack, and each can be reverted alone. D1 lands first.

## Open Questions

- Is the incremental summary of D4 necessary? D1 answers this. The decision does not change the spec.
