# Proposal

## Why

The core computes only the basic classic shot parameters and three hold values (`hold_mr_mm`, `hold_sd_x_mm`, `hold_sd_y_mm`). The extended stability and release metrics of docs/11 §3.1 and §3.2 do not exist. Non-shot episodes have no metrics. The M8 analysis tabs, scope graphs, history and PDF report need these values. This change is the first slice of the M8 umbrella `m8-analytics-history-exports-tools` (see its `audit.md`).

## What Changes

- Add the extended hold metrics over W[−C, 0], relative to the AAP: `hold_sd_mm`, `hold_ellipse_area_mm2`, `hold_ellipse_angle_deg`, `hold_ratio_pct`, `hold_freq_hz` and `settling`.
- Add the release metrics at the shot: `rel_v_mm_s`, `rel_a_mm_s2`, `rel_dir_deg`, `rel_inward`, `rel_since_reversal_ms`, `coord_slope_mm_s`, `shift_best_ms`, `shift_best_tenths` and the experimental `release_quality`.
- Register each new metric in the metric registry (FR-MET-009), so the shot table, the metric picker and the session aggregates show it with no new UI code.
- Compute the §3.1 hold metrics for each stored non-shot episode, over its last C ms and over its whole duration, with its duration. Return them in `GET /api/v1/sessions/{id}/episodes`.
- Add the metric test vectors MV10 to MV15 to docs/11 §7. Refine docs/11 §2.6, §3.1, §3.2 and §3.4, and docs/17, where this change fixes a detail that the docs leave open.
- Move FR-MET-003 and FR-MET-008 out of the umbrella delta spec `metrics`.

Requirement ids: FR-MET-003, FR-MET-008.

Out of scope:
- FR-MET-002 and FR-MET-006. They go to the next change, `m8-metric-params`. That change makes the station read every `metrics.*` key, adds the 10a0, DA and aiming-zone modes and the recompute of all windows, and adds the correlation statistics. Until then, the station uses the schema defaults, as it does now. One exception: the episode metrics use the stored control time of the session.
- FR-PAR-020 (`score_hold`, `score_aim`, `score_trigger`). It is experimental.
- FR-PAR-013 (ballistic lead). Q-PAR-1 is open.
- The `recoil` flag on follow-through metrics for live fire.
- Any UI for episode metrics. The episode list and replay are FR-REP-005 in `m8-replay-overlays`.
- A per-metric display scale. `shift_best_tenths` shows as integer tenths, as A16 requires for storage.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `metrics`: FR-MET-003 (ADDED), FR-MET-008 (ADDED). Both move from `m8-analytics-history-exports-tools`.

## Impact

- `crates/oosst-core/src/metrics/`: the `core.hold` analyzer gets the new hold metrics, and a new `core.release` analyzer computes the release metrics. The registry gets the new definitions. A new pure function computes the episode hold metrics. `MetricParams` gets the release-quality weights.
- `crates/oosst-station/src/history/`: the episode rows get a `metrics` object.
- Live metrics (`oosst_core::live`) run every analyzer. The sway spectrum adds work on each live update. The design limits that cost.
- `oosst-spec/docs/11` §2.6, §3.1, §3.2, §3.4, §7 and `oosst-spec/docs/17` (episodes endpoint).
- `openspec/changes/m8-analytics-history-exports-tools`: its `metrics` delta loses FR-MET-003 and FR-MET-008. Its task 1.1 names this change.
- No new dependency. No data migration: metrics are derived (A9), and history recomputes them on read.
