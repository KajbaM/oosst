# Proposal: input-view

## Why

The 1 h and 2 h soaks fail the p95 drift check of NFR-REL-002 (`openspec/GAPS.md`, "Soak"). The aim latency stages of `shot-work-flat` task 1.2 show the cause: the input loop asks the session actor each 20 ms for a copy of the whole session snapshot, and it waits for the answer before it forwards the camera samples. The copy has all shots, so it grows with the session.

Measured in a 1 h soak on 2026-12-10 (release, idle development host, 4 to 248 shots):

| | Start | End |
|---|---|---|
| Snapshot round trip of the input loop, p50 | 0.033 ms | 1.389 ms |
| Snapshot round trip of the input loop, p95 | 0.066 ms | 2.137 ms |
| Aim latency p95 of the classified samples | 7.26 ms | 11.06 ms |
| Aim latency p95 of the provisional samples | 5.47 ms | 6.23 ms |
| Aim latency p95 | 6.56 ms | 7.71 ms |

Over the 56 diagnostics samples of the soak, the aim latency p95 correlates with the shot count (0.70) and with the round trip p95 (0.68). It does not correlate with the vision stage (0.11). The actor load test gives 1.95 ms for `rest_snapshot` at 900 shots. At 50 requests each second, that is about 10 % of the actor time, and the camera samples wait in the command queue of the actor meanwhile.

## What Changes

- The input loop asks the actor for an `InputView`: the 8 session fields that the input loop and the shot decider read (`session_id`, `status`, `input_mode`, `target_id`, `preview`, `phase_accepts_shots`, `fire_mode`, `now_us`). The actor syncs its snapshot as for `GET /api/v1/session`, then copies only these fields (0.1 µs at each session size). `GET /api/v1/session`, the `welcome` snapshot and the other readers keep the full snapshot.
- `GET /api/v1/diagnostics` shows the aim latency in three stages, `session.aim_latency_stages_ms` (from `shot-work-flat` task 1.2, in the same stack).
- Spec: NFR-LAT-001 gets two scenarios: the input loop request does not grow with the session, and the latency stages add up to the aim latency.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-latency`: NFR-LAT-001 (aim sample handed to client sockets) gets the scenarios "The input loop request does not grow with the session" and "The aim latency stages add up to the aim latency".

Requirement ids: NFR-LAT-001 (modified), NFR-REL-002 (the soak drift check that this change fixes), NFR-LAT-004 (the shot decider reads the input view).

## Impact

- Station: `session_actor/view.rs` (`InputView`), `session_actor/mod.rs` (`Command::InputView`, `input_view`), `main.rs` (`run_inputs`, `audio_step`), `shot_decision.rs` (`poll`, `decide`, `actor_reason`).
- Tests: `nfr_rel_002_input_view_has_the_snapshot_fields`, the shot decider tests, the actor load test (`input_view` and `rest_snapshot` times), the soak.
- Docs: `openspec/GAPS.md` ("Soak"), docs/17 (diagnostics, done in `shot-work-flat` 1.2).
- `shot-work-flat`: its "Why" names the actor steps as the cause of the drift. This change shows another cause, so `shot-work-flat` gets an update: it keeps the goal of flat actor steps, without the claim that they fix the drift.

## Out of scope

- The shot and write steps of the actor that grow with the session (`shot-work-flat`).
- The drift check method of the soak (one diagnostics sample of about 160 to 1200 aim samples at each end). If the drift check still fails after this change, a change of the method gets its own proposal.
