# Design

## Context

See proposal.md for the defects. Current code paths:

- `oosst_core::trace::LiveTrace` holds the trace after the post-shot window. `push_flagged` drops each sample while the trace is held. Re-arm needs `left_target`. `left_target` comes from `outside_since`. Two things set `outside_since`: a sample outside the canvas, and `observe_absence`.
- The session actor calls `observe_absence` only from `report_tracking_lost`. `camera_rejected` calls `report_tracking_lost` only on a change from TRACKING to lost. `EpisodeTracker` makes each sample invisible while the trace is held (`held_trace`). The aiming state thus leaves TRACKING when the hold starts. A later target loss then never reaches the trace.
- `record_trace_point` records only the samples that the live trace keeps. History finds the trace of a shot by `shot.episode_start_us` and `t_us <= shot end` in the `aim.v1` stream.
- `promote` calls `create_shot`. `create_shot` takes `episode_start_us` from the current live trace, or the shot time. It takes `episode_id` from the open episode only. It computes metrics from the current live trace only.

Architecture rules that apply: A1 (domain logic in the core), A5 (the session actor is the single writer), A7 (one session clock).

## Goals / Non-Goals

**Goals:**
- The re-arm rule of docs/08 §7 works when the camera loses the target.
- Each aim sample of a camera session is in the `aim.v1` stream, also while the trace is held.
- A promoted shot finds its run by shot time, also after a later episode has started.
- History navigation scrolls only the shot list.

**Non-Goals:**
- No change to the live display. The held run is not drawn.
- No change to the stall path (`tracking_lost` without frames).
- No repair of stored sessions.
- No change to the History replay start (bug 3).

## Decisions

### D1. Report target loss to the trace while the trace is held

`LiveTrace` gets `is_held()`: the trace has a shot, its post-shot window has ended, and it has not re-armed. `camera_rejected` calls `trace_gate.observe_absence(t_us)` when the aiming state leaves TRACKING (as now), or when `is_held()` is true. `observe_absence` is idempotent: it keeps the first `outside_since`. A sample inside the canvas clears `outside_since`, so a short return cancels the countdown, as docs/08 §7 says. The `tracking_lost` event stays as it is.

Alternatives:
- Report each frame without an aim point. Rejected: before a shot, one bad frame would set `currently_outside` and make `can_shoot_at` false. A real shot at that frame would be rejected.
- Change `AimingMachine` to stay in TRACKING while held. Rejected: the machine is correct. The held state is a station rule on top of the machine.

### D2. Held runs in the core trace

`LiveTrace` keeps the held runs since the hold started: `Vec<HeldRun { start_us, points }>`. While the trace is held:
- A sample inside the canvas goes to the last run. It starts a new run when no run exists or the gap since the last held sample is longer than `trace.trace_gap_ms`. A shorter gap sets `break_before` on the sample, as in the trace.
- A sample outside the canvas, or a target loss, adds no point. It sets a break for the next point.
- The re-arm (`start_next`) clears the held runs.
- The total held points stay at or below `MAX_POINTS`. The oldest points go first.
- `translate_from` moves the held points too (FR-CAL-014).

The logic stays in the core (A1). The core decides the run boundaries. `trace.trace_gap_ms` goes to `LiveTrace` with the other trace settings.

Alternative: the station keeps the dropped samples. Rejected: the run boundaries are domain logic (A1). The WASM trace in the client would not get the same rule.

### D3. Record held samples in the `aim.v1` stream

`record_trace_point` records the newest point of the live trace (as now) or, while held, the newest held point with its run's `start_us` as `episode_start_us`. The stream writer already starts a new stream segment when `episode_start_us` changes. Only one of the two sources gets points at a time, so the stream stays in time order. `stream.meta_json.recorded` keeps the value `accepted_trace`, because no reader uses it. docs/16 §5.3 says that the stream also has held runs.

### D4. Find the run of a promoted shot by its time

The session actor keeps `runs: Vec<RunSpan { start_us, last_us, episode_id }>` for the session. Each recorded point updates the last span or adds one. The actor also keeps the recorded points of the last 120 s (`display.max_trace_s` maximum) in a ring for metrics.

`promote(t_us)`:
1. Find the span with `start_us <= t_us <= last_us`. If none contains `t_us`, take the latest span with `start_us <= t_us` and `t_us - last_us <= trace.trace_gap_ms`. If still none, keep today's behaviour: the trace start is the shot time.
2. Episode: if the span's episode is open, add the shot to it (as now). If the span's episode is stored, add the shot to the stored episode. No new event type is needed: History reads the stored episode. If the span has no episode (a held run, or a discarded non-shot episode), `EpisodeTracker` stores a new shot episode from `start_us` to `min(last_us, t_us + post_shot_ms)` and sends `episode.end` for it.
3. Metrics: compute them from the ring points of that span. If the span is older than the ring, metrics stay `null`, and the shot gets `low_coverage`.

`create_shot` gets the trace start and the episode as arguments, so that `promote` does not read the current live trace. A promoted shot still does not latch the live trace.

Alternative: read the points back from the database for each promote. Rejected: the actor must not block on storage (A5). The 120 s ring covers a promote from the event log during training.

### D5. History list scroll area

`.history-shots .table-scroll` gets `max-height: min(60vh, 32rem)`. The table header is already sticky. A web helper `scrollRowIntoArea(area, row)` compares the bounding boxes and changes `area.scrollTop` only. It does not call `scrollIntoView`, which also scrolls the page. The helper is in its own module with a unit test.

Alternative: no scroll at all. Rejected: docs/13 §6.1 asks that the list shows the selected row.

### D6. ADR-014

ADR-014 in docs/15 records D2 and D3: held runs are domain logic in the core, and the `aim.v1` stream records every aim sample of a camera session.

## Risks / Trade-offs

- [More data in `aim.v1`] → A held run is only as long as the shooter aims without a re-arm. At 100 fps a sample is 28 bytes, about 2.8 KB/s.
- [Promote of a run older than 120 s has no metrics] → The trace and the episode are still correct. The shot shows `low_coverage`. A History recompute fills the metrics after the session ends.
- [The E2E assertion changes] → The new assertion is stricter: the page must not move, and the row must be visible in the list area.
- [FR-REP-002 delta conflicts with `history-shot-navigation`] → This delta copies that change's text. Archive `history-shot-navigation` before this change.
- [Existing promoted shots keep the wrong trace] → No repair. The samples were never recorded.

## Migration Plan

No schema change and no settings change. Rollback is a revert of the commits. New sessions only.
