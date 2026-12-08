# Design: actor-flush-load

## Context

See proposal.md, "Why", for the problem. The current code paths:

- The actor loop (`session_actor/mod.rs`) runs `commit_history` after a command or tick when `actor.dirty` is true, or when `storage.stream_flush_ms` minus `FLUSH_MARGIN` has passed and `periodic_save_due()` is true. `periodic_save_due()` is true for each session that is not ended, so a running session gets a full commit about every second.
- `commit_history` calls `sync_snapshot`, builds a `SaveRequest` with `actor.snapshot.clone()`, waits for `writer.commit(request)`, then sets `saved.snapshot = actor.snapshot.clone()` and `saved.engine.clone_from(&actor.engine)`. `saved` is the rollback state after a failed write (NFR-REL-001).
- The writer `save` (`history/mod.rs`) serializes the full snapshot into `session.snapshot_json`, then `rows::sync` formats one row text for each phase, series, shot and episode and compares it with `RowCache`. It writes only the changed rows.
- `mark_changed()` sets `dirty`. Shots, edits and lifecycle changes call it. Episodes, sound events, the clock, the timer and the rejection counts change without it.
- `recover_interrupted` reads `session.snapshot_json` of each interrupted session, sets the status `recovered`, and keeps the `duration_us` column.
- `shot_points: BTreeMap<u32, Vec<TracePoint>>` keeps W[−C − 0.5 s, 0] of each shot. Each new shot runs `center_metrics` for each kept shot.

## Goals / Non-Goals

**Goals:**

- The work of a periodic write without a change does not grow with the number of shots.
- One snapshot copy for each full commit, not two.
- Less heap for each shot, with the same metric values.
- Numbers before and after each fix, from the same measurement.

**Non-Goals:**

- A change of the stored data or of its schema (A12).
- A change of what the station publishes, or when.
- A periodic write that the actor does not wait for (proposal, "Out of scope").

## Decisions

### D1. Measure the actor work at 900 shots first

An ignored test `nfr_rel_002_actor_load_at_900_shots` in `session_actor` drives an actor with a manual clock and a History writer on a temporary library. It feeds camera samples at 250 Hz and a shot every 8 s up to 900 shots, as in the soak. It prints:

- the time of each full commit, each periodic write, each `publish_state` and each metrics patch (median and p95 over the last 100);
- the bytes of each part: the JSON length of the snapshot and of the `state` message, `capacity × size_of` of `shot_points`, the engine shots, the saved copies, and the text bytes of `RowCache`.

The test uses no global allocator of its own. The station unit tests share one binary, and a counting allocator would change all of them.

It prints only and asserts nothing, so it does not fail on a slow host. Task 1 runs it before each fix and after it, and writes the numbers in `openspec/GAPS.md` ("Soak").

Alternative: a heap profile of the 2 h soak only. It shows the allocation sites, but not the time of the actor parts, and it needs 2 h for each try. The jemalloc profile of 2026-12-08 supplements D1, it does not replace it.

### D2. A light periodic write

The actor keeps `writes_since_full: u32`. After a command or tick:

- `dirty`: full commit, as now. `writes_since_full = 0`.
- not `dirty`, flush time passed, `periodic_save_due()`, and `writes_since_full + 1 < 10`: light write. `writes_since_full += 1`.
- not `dirty`, flush time passed, `periodic_save_due()`, and `writes_since_full + 1 = 10`: full commit. `writes_since_full = 0`.

A light write is a `SaveRequest` with `light: Some(LightWrite { duration_us })`, the new aim points and the stream records. Its snapshot is the `Arc` of the last full write, without a copy; the aim and stream writers read only its session id, input mode and status, which a light write never changes. The writer (`save_light`) stores the samples in one transaction (`aim.write`, `streams.write`) and runs `UPDATE session SET duration_us=?, updated_utc=now`. It does not serialize the snapshot and it does not run `rows::sync`. On a failure the actor puts the samples back into its pending lists and runs the same rollback as a full write.

The factor 10 is a constant (`FULL_WRITE_EVERY`), not a setting. The recovered snapshot is then at most 10 × `storage.stream_flush_ms` old. docs/21 gets an open question if it must be a setting.

A light write also needs: no pending shift, delete, profile, snippet or calibration event, the same session id, input mode and status as the last full write. Snippets update `sound_event` rows, and only a full write stores these rows. The writer asserts in debug builds that a light request has no shift, snippet or calibration event.

Audit of the snapshot changes (task 2.1, 2026-12-08):

- These call `mark_changed`, so the next write is full: a shot and each shot change, a sound event (also a rejected decision), the end of an episode, each effect of the session engine (status, phase, audit, target swap start and end), a stored or capped snippet, a session warning, a correction and a zero change.
- These change without `mark_changed`: `now_us`, `elapsed_us`, `timer`, `summary`, `actions`, `aiming_state`, `current_episode_id`, `phase_accepts_shots`, the target swap countdown (`sync_swap`) and `snippets_dropped`. `sync_snapshot` derives all of them from the engine and the episode tracker, except `snippets_dropped`, which is a diagnostic count. A crash can lose at most 10 s of them. `duration_us` stays current, because each light write stores it.
- Each episode end is a full write. If the measurement shows that episode ends make most writes full, a later change can store the episode rows in the light write.

Alternatives:

- Store `snapshot_json` without the shots, because the `shot` rows have them. This changes the readers and the recovery, and it needs a migration (A12).
- Write a JSON patch of the snapshot. This is complex, and SQLite cannot apply it to the stored text without a full rewrite.
- Write the snapshot only when it changed. This needs a change mark for each field that changes without `dirty` (episodes, clock, timer). The fixed refresh is simpler and bounds the age.

### D3. One `Arc<Snapshot>` for the commit and the rollback state

`SaveRequest.snapshot` and `Saved.snapshot` become `Arc<Snapshot>`. `commit_history` makes one clone, gives an `Arc::clone` to the writer, and keeps the `Arc` in `saved` after a successful commit. A rollback clones out of the `Arc`. Rollbacks are rare.

`saved.engine.clone_from` stays, but it runs only for a full commit.

With D2, `saved` changes only at a full commit. A rollback after a failed write then goes back to the last full commit. The library has this state too, so the live session and the library agree after the rollback. Today a rollback goes back at most one second.

### D4. Smaller kept samples, only if D1 shows them as a large part

If D1 shows `shot_points` as 25 % or more of the heap growth for each shot, the actor keeps a compact sample type. It keeps only the fields that `run_center_analyzers` reads, without `seq`. The time is an `i32` offset from the shot time, which is enough for ±2147 s. x and y stay `f64`, so the values do not change. The analyzers get the samples back as `TracePoint` values, or they read the compact type through a small trait in the core (A2: one implementation).

The implementation also checks if the 0.5 s margin before W[−C, 0] is necessary. If only the first sample before −C is necessary, the actor keeps W[−C, 0] plus that sample.

A test compares the patch values of a session with and without the compact samples, bit for bit.

Alternative: `f32` coordinates. This changes the metric values, and a recompute in History would then differ from the live values (A9, A15). Rejected.

## Risks / Trade-offs

- [A field that changes without `dirty` must be durable at once] → Task 2.1 lists each snapshot change that does not call `mark_changed`, and marks each one that a crash must not lose. The recovery test covers the shots and the duration.
- [The recovered snapshot is up to 10 s old in its episodes, sound events and timer] → The shots and the samples are current. The FR-DATA-002 scenario states the bound. Today the bound is about 1 s.
- [D2 does not remove the cost of a full commit] → A session with many changes still runs full commits. Shots come every few seconds, so most writes are light. D1 shows the rest. A later change can write the snapshot without the shots.
- [The measurement and the soak disagree] → The soak is the acceptance check. D1 is only a guide.

## Migration Plan

No data migration. The change touches only the write path. To roll back, revert the pull requests.

## Open Questions

- Must the factor 10 of D2 be a setting? The default answer is no. docs/21 gets the question.
