# Design

## Context

See proposal.md for the motivation. Code positions are of branch `shots-v13`.

- `run_actor_with_history` (`session_actor/mod.rs`) handles one command or tick, then writes when the state changed or the flush time has passed, then sends the staged messages. `commit_history` and `periodic_write` await `HistoryWriter::commit`, so the loop stops for the time of the commit.
- All messages of the actor, also the aim samples, go through one staging queue (`pending`) and leave after the write.
- A write moves the pending rows (`recorded_points`, `pending_shifts`, `pending_snippets`, `pending_calibration_events`, `pending_streams`) into the request. After a failure it puts them back and calls `rollback` with the state of the last full write (`Saved`).
- The writer thread does the requests in order, one at a time.
- The input loop (`run_inputs` in `main.rs`) forwards the samples each 5 ms through the command channel (128 entries). It also waits for the actor in two places: the answer of `Command::InputView` each 20 ms, and the answer of `Command::AudioShot` after its commit (`ShotDecider::decide`).
- The vision thread writes each sample into a ring of 512 slots and does not wait. `forward_overruns` counts the samples that the input loop did not read in time.
- The camera drops (`pipeline_drops`) occur in the queue of 3 frames between the capture thread and the vision thread. The actor has no effect on this queue.

## Goals / Non-Goals

**Goals:**

- A commit of any length up to the limit (D7) does not delay the aim samples and loses no camera sample.
- No shot, edit or lifecycle change goes to a client before its commit (NFR-REL-001).
- One writer of the session state (A5), bounded memory (A4), and each limit counted (A10).

**Non-Goals:**

- Faster commits, fewer checkpoints, and the pipeline drops.
- A shorter time from a shot to `shot.created`. This time contains the commit, as now.

## Decisions

### D1: One write in progress, and one next write

`session_actor/outbox.rs` holds `in_flight: Option<InFlight>` and a `staged` batch. A batch has the held messages and the held command answers.

- **Start:** build the request as now, take the pending rows and the staged batch, copy the engine state, and send the request. `dirty` and `patch_unsaved` become false at this time, so a later change marks the next write.
- **End:** the loop gets a new `select!` branch for the answer of the writer. On success it sets `Saved` to the snapshot and the engine of the request (not of the actor now), then gives the answers of the batch, then sends its messages, each in their order.
- **Next write:** it starts at the end of the write in progress and after the waiting commands (D3), when the state changed or the flush time has passed. The flush time counts from the start of the last write, because the samples of a write are from its start.

Many changes during one slow write give one next write. So the outbox needs no queue of requests, and the memory for snapshots is at most two copies.

Alternative: a queue of requests. Rejected: each request is a full snapshot, a failure must cancel all later requests, and a slow disk gets more work.

Alternative: only the periodic and light writes do not wait. Rejected: in run 50762056922, most of the large waits are full writes, and one wait of more than 250 ms in a window of 5 s is sufficient to break the p95 limit.

Alternative: a larger ring and a larger command channel. Rejected: no sample is lost, but the live trace still stops and the latency stays.

Alternative: the checkpoint on a second connection. Not selected: the commit sync also takes up to 2.12 s without a checkpoint.

### D2: Only aim samples go out during a write

During a write, the messages of the channels `aim` and `aim.retract` go to the clients at once. All other messages go into the staged batch: `state`, `shot`, `episode`, `sound`, `timer` and `notes`. When no write is in progress and the state did not change, the messages go out at once, as now.

Aim samples have no commit rule now either: between two periodic writes they go out before they are stored. Each channel has its own sequence, and the order in each channel does not change (A6).

### D3: Commands during a write

| Command | During a write |
|---|---|
| `CameraSample`, `CalibrationVersion`, `TrackingLost`, `AudioRejected`, `SoundEnvelope`, `AudioSnippet`, `AudioEnvelope`, `Perf` | Apply at once. Rows and changes go into the next write. |
| `InputView`, `Diagnostics`, `ClockOrigin`, `WizardTap` | Answer at once. The input loop waits for the `InputView` and `WizardTap` answers, so a wait would stop the camera samples. |
| `AudioShot`, `CameraShot` | Apply at once. The answer goes into the staged batch, after the next write. A refused shot gets its answer at once, as now. |
| All others (`Action`, `NewSession`, `Snapshot`, corrections, stored jobs, `Shutdown`, settings) | Wait in order in a list until no write is in progress. |

`Snapshot` waits, because its answer goes to clients and can contain a change that is not committed. When it runs with such a change, its answer goes into the staged batch, and after a failed write the reader gets the state of the rollback. `InputView` is internal to the station. A shot is not in the waiting list, because it must be on time against the camera samples: its episode and its follow-through must be the same as without a slow commit.

So a shot can run before a command that arrived earlier and waits. When a `Pause` or an `End` waits, the session still runs, and the shot counts. The result is the same as for a `Pause` or an `End` that arrives after the shot.

### D4: A failed write

On a failure the actor puts the rows of the request in front of the rows that came later, calls `rollback` with `Saved`, discards the messages of both batches, and answers all commands of both batches with "History write failed". Then it sends the `error` and `state` messages at once, because the next write can fail too, and runs the waiting commands on the paused session. The next write starts in the next iteration of the loop, so a broken disk makes no busy loop. Aim samples that went out stay out. They are in the pending rows, so the next write stores them.

### D5: The input loop does not wait for a shot answer

`ShotDecider` keeps the decision with its answer channel in one slot, `awaiting`. Each tick checks the slot without a wait. While the slot is full, the decider makes no new decision, so the accepted-shot history of the gates (G1 to G7) has the same order as now. The work after the answer (history, teach sample, envelope wait, `trigger` message) moves into one function that runs when the answer arrives. So an accepted `trigger` still goes out only after the commit.

### D6: Waits that stay

- `NewSession`, stored jobs, library jobs, annotations and `Shutdown` run only without a write in progress, and they await their own writes. They are not part of live aiming, except annotations, which are rare.
- A write that first creates a calibration profile (target swap) or deletes a session awaits these steps as now.
- A lossless source (`replay`, `record-raw --simulate`) awaits each write and each shot answer. Its result must not depend on the time of a commit (A15, FR-DATA-009).

### D7: Limit

The actor stops its input when a write takes longer than 10 s, or when 64 commands wait. It then waits for the end of the write, which is the present behaviour. SQLite gives up a locked library after 5 s, so only a very slow disk reaches 10 s. The station logs one warning for each occurrence and counts it.

`session.history_outbox` in the diagnostics has `in_flight_us` (`null` without a write), `held_messages`, `waiting_commands` and `limit_count`. `session.history_wait_us` keeps its name and form. It gives the time from the start of a write to its answer, which is now the time that the held messages wait.

### D8: Trace limit in a crash

A write contains the samples up to its start. The next write starts at most 0.85 s later (`FLUSH_MARGIN`) or at the end of the write, when this is later. So a crash loses at most 1 s of trace when each commit takes at most 100 ms. Else it loses at most 1 s plus the time of the last two commits. Shots, edits and lifecycle changes have no such limit: they go out only after their commit.

Now, the clients get no sample during a slow commit, so the stored trace ends at most 1 s before the last *published* sample. The samples of the stall are in memory and a crash loses them too. The change makes this loss visible in the requirement.

### D9: ADR-025

docs/15 gets ADR-025 "The session actor does not wait for a History commit", with D1 to D4 and the options of D1. The ADR refers to ADR-024. The row "A write outbox" of ADR-024 gets a link to it.

## Risks / Trade-offs

- [A message goes out before its commit] → one function decides which channels go out during a write. A test stalls the writer, does each kind of change, and checks that no message other than aim arrives before the commit.
- [The state of `Saved` and of the actor differ after a write] → `Saved` takes the copies of the request. The rollback test makes changes during a write that fails.
- [An answer never arrives, for example when the writer thread stops] → a closed answer channel is a failed write (D4).
- [A shot and a waiting command change their order] → D3 gives the rule, and a test covers `End` followed by a shot during a write.
- [`end` of a session waits, and samples continue] → the engine uses the time at which the command runs, as now after a slow commit.
- [The change is not necessary after a2] → the project owner asked for the implementation before the Nightly results (2026-12-21). Task 1.1 reads them before the merge.
- [The rollback of a long write discards more events] → at most the events of the write time. The failure message is the same.

## Migration Plan

No stored format changes. A revert of the pull requests gives the present behaviour.

## Open Questions

None. The project owner approved the changed trace limit of NFR-REL-001 (D8) on 2026-12-21.
