# Proposal: live-metrics-consistency

## Why

The guard test of `shot-work-flat` task 2.1 (`nfr_rel_002_fr_met_002_live_metrics_equal_a_recompute`) shows that the live metric values of a session differ from a recompute of the stored session (2026-12-10, task notes of `shot-work-flat`):

- After a placement correction (FR-CAL-014), the actor moves the shots and the samples, but it patches only the centre values (`p10a0`, `p10a5`, `da_mm`). Values that depend on the position, such as `aap_off_mm` and `p10_0`, keep their old values. Shot 1 shows `aap_off_mm` 0.0 live and 2.55 in the recompute. The actor cannot compute these values again: it keeps only the samples of W[−C, 0] of each shot.
- A promoted late shot (docs/09 §5.3) gets its metrics from the live trace gate, which then holds only the trace after the last shot. Its trace values are `null` live, and the recompute gives values (`aap_dev_mm` 1.414).
- Three rules give the previous shot of `interval_s`: the live actor uses the latest counted shot before the shot, the recompute job the shot with the next lower number, and the History metrics read the shot before it in the list. After a delete the three give different values. This breaks A2 (one implementation of each domain rule).

So the user sees other values live than in History for the same session. Without the correction and the promotion, the live values of 120 shots equal the recompute bit for bit.

## What Changes

- After a full write that stores a placement correction, a promoted shot or a shot edit that changes which shots count, the station computes the metrics of the changed shots from the stored session, off the session actor, with the function of the recompute job. The actor applies the result when the shot list did not change since the job started (`shots_revision`), and sends `shot.metrics_patch`. Else it starts the job again.
- One rule for the previous shot of a shot, in the core: the latest shot before it that counts in the results (the live rule today). The actor, the History reads and the recompute job use it. Open question Q-MET-5 records the default.
- `shot-work-flat` task 2.1 becomes a guard test that passes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `metrics`: FR-MET-002 gets the scenarios "Live metrics after a placement correction", "Live metrics of a promoted shot" and "One rule for the previous shot".

Requirement ids: FR-MET-002 (modified), FR-DATA-007 (recompute, same function), FR-CAL-014 (correction), FR-SHOT-006 (metrics patch), FR-NET-010 (`shots_revision`).

## Impact

- Core: `metrics` (the previous-shot rule).
- Station: `session_actor/shots.rs` (`apply_correction_plan`, `promote`, `previous_shot_us`), `session_actor/mod.rs` (the job command after a full write), `history/mod.rs` and `history/recompute.rs` (the metrics of named shots, the previous-shot rule).
- Stored data: no schema change. The recompute job and the History reads give other `interval_s` values for a shot after a deleted shot. A recompute stamps them with the core version (A9).
- Docs: docs/11 §2 (previous shot), docs/21 (Q-MET-5).
