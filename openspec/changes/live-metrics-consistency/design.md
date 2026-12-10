# Design: live-metrics-consistency

## Context

The live actor computes the metrics of a shot at the shot from its trace gate, and it patches the centre values of all shots after each shot (`patch_mpi_metrics`). For this it keeps W[−C, 0] plus a margin of each shot (`shot_points`). The stored session has all samples (`aim.v1`), and the recompute job (`history/recompute.rs`) and the History metrics read (`HistoryStore::session_metrics`) compute all values from them with `oosst_core::metrics::shot_metrics`.

## Goals / Non-Goals

**Goals:**

- Live values equal the recompute of the stored session after a correction and after a promotion.
- One previous-shot rule (A2).

**Non-Goals:**

- Live values during the 2 s after the change. The clients show the old values until the patch.
- A change of the stored schema or of the protocol.

## Decisions

### D1. Metrics of named shots from the stored session, off the actor

`HistoryWriter` gets `shot_metrics(session_id, numbers, control_ms)`. The writer thread computes the values with the same function as the recompute job, after the writes that wait in its queue, so the values include the last full write. The actor marks the changed shot numbers when it applies a correction plan (the moved shots), a promotion (the promoted shot and the next counted shot) or a shot edit that changes the counting state of a shot (delete, restore, exclude, include: the next counted shot, for `interval_s`). After the next full write it spawns a task that awaits the result and sends it back as a command, with the `shots_revision` of the request. The actor applies the values only when the revision is the same (A5: only the actor changes the session state). Else it requests the values again.

Alternative: keep the whole trace of each shot in the actor. At 900 shots that is about 12 MB more (task notes of `actor-flush-load`). Rejected.

Alternative: compute in the actor from samples read through the writer. Rejected: the actor must not wait for the disk (A4).

### D2. The previous shot in the core

`oosst_core::metrics::previous_shot_us(shots, t_us)` takes `(t_us, counts_in_results)` of the shots and returns the latest counted shot time before `t_us`. The actor (`previous_shot_us`), the recompute job and `session_metrics` call it. A deleted or excluded shot is not a previous shot. This is the live rule today, so the live values do not change. Q-MET-5 in docs/21 records it as the default.

## Risks / Trade-offs

- [A second correction while a job runs] → The revision check drops the old result and requests the values again.
- [The writer queue is long] → The job waits behind the writes. The 2 s of the scenarios hold with the writer times of `shot-work-flat` (a full write at 900 shots is 13.6 ms).
- [Stored `interval_s` values change after a recompute] → Only for a shot after a deleted or excluded shot. A recompute stamps the values with the core version (A9).

## Migration Plan

No schema migration. Two pull requests in a stack: D2 first (core rule and its use), then D1.

## Open Questions

- Q-MET-5: is a deleted shot a previous shot for `interval_s`? Default: no (the latest counted shot).
