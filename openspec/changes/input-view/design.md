# Design: input-view

## Context

`run_inputs` (`main.rs`) ticks each 5 ms (`INPUT_TICK`). Each fourth tick is a housekeeping tick: it sends `Command::Snapshot` to the session actor, waits for the reply, and only then forwards the new camera samples (`forward_and_watch`) and polls the shot decider. The actor answers with `rest_snapshot()`: a sync of the derived views when they are stale, then `self.snapshot.clone()` with all shots, episodes and sound events. The input loop reads 8 fields of it.

So the forward of the camera samples on each housekeeping tick waits for the copy. A held sample that the tracker classifies during this wait is forwarded as classified only, with the look-ahead frame in its latency. The other commands of the actor, the camera samples among them, wait in the command queue while the actor copies.

## Goals / Non-Goals

**Goals:**

- The request of the input loop takes the same time at each session size.
- The input loop and the shot decider get the same values as before.

**Non-Goals:**

- A change of `GET /api/v1/session`, the `welcome` snapshot or the protocol.
- A change of the housekeeping period or of the input tick.

## Decisions

### D1. A small input view in place of the snapshot

`InputView` (`session_actor/view.rs`) has the 8 fields. `Actor::input_view` runs the same sync as `rest_snapshot` (`sync_for_read`: the clock views always, the derived views after a change) and copies the fields. `From<&Snapshot>` gives the same view from a full snapshot, for the tests and for a check of equal values.

Alternative: the actor publishes the input fields in an `ArcSwap` after each change, and the input loop reads them without a command. This removes the round trip, but the actor must then publish after each change of each field, and `now_us` changes each tick. Rejected: more code paths, and the round trip of the small view is short (0.1 µs of actor work).

Alternative: `Snapshot.shots` as `Vec<Arc<ShotView>>` (`shot-work-flat` D6). The copy then copies pointers, but still once for each shot. Rejected as the fix for the input loop.

### D2. Measurement

The actor load test prints the time of `input_view` and `rest_snapshot` at each shot count. The soak prints the stage values each 5 min. The experiment of 2026-12-10 (round trip and latency by sample kind) is not merged; its numbers are in the proposal.

## Risks / Trade-offs

- [A field that the decider needs is missing in the view] → The compiler checks it: `poll` and `decide` take `&InputView`. The test compares the view with the snapshot fields, also after a change.
- [The drift has a second cause] → The 1 h and 2 h soaks with the fix show it (tasks 2.1, 2.2). The design does not claim more than the round trip.

## Migration Plan

No data migration. One pull request, stacked on `shot-work-flat` group 1 (the latency stages).
