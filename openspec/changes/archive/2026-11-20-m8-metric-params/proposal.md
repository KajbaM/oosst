# Proposal

## Why

The station computes every shot metric with the schema defaults (`MetricParams::default()`). The session settings `metrics.s2_window_ms`, `metrics.speed_smoothing_ms`, `metrics.followthrough_ms`, `metrics.aiming_zone`, `metrics.ten_a_center`, `metrics.da_mode` and `metrics.release_quality_weights` have no effect, and the core does not implement the non-default options of the three modes. The 10a0 centre is always the MPI of all counted shots, not the MPI of the shot's kind group. The core has no correlation statistics, which the M8 analysis tabs need. This change is the second slice of `m8-analytics-history-exports-tools` (see its `audit.md`), after `m8-metric-engine`.

## What Changes

- Implement every option of `metrics.aiming_zone` (`card`, `scoring_area`, `black_x2`, `episode`), `metrics.ten_a_center` (`mpi_session` by kind group, `mpi_series`, `mpi_causal`, `aap`) and `metrics.da_mode` (`center_to_shot`, `aap_to_shot`, `mpi_to_shot`) in the core (docs/11 §2.1–§2.3).
- Compute the 10a0 centre and the session MPI of each shot in the core, by kind group, with the selected mode.
- Make the session actor compute shot metrics with the `metrics.*` values of the session settings.
- Make History reads and the recompute job use the `metrics.*` values of the stored session settings. The control time of a request or of the last recompute still applies, as now.
- Add the correlation statistics of docs/11 §5 to the core: n, Pearson r, the regression slope and intercept, and the two-sided p-value (t-test, df = n − 2). Return values only when n ≥ a minimum n (`analysis.min_n_correlation`). Export them through `oosst-wasm`.
- Add metric test vectors for the modes and the correlation to docs/11 §7.
- Move FR-MET-002 and FR-MET-006 out of the umbrella delta spec `metrics`.

Requirement ids: FR-MET-002, FR-MET-006.

Out of scope:
- The live trace metrics in the web client. They keep the control time of `analysis.preferences` and the defaults of the other windows and modes. `openspec/GAPS.md` gets this item. A later change gives the client the session metric settings.
- Settings page controls for `metrics.*` (FR-SET-006, `m8-settings-display`). The keys keep their `gap` exemption in `settingsCoverage.test.ts`, with a new reason.
- The correlation scatter and the other analysis views (`m8-analysis-tabs`). This change gives them the core function only.
- New `params` of `POST /api/v1/sessions/{id}/recompute` other than `control_time_ms`.
- Spearman ρ (optional in docs/11 §5).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `metrics`: FR-MET-002 (ADDED), FR-MET-006 (ADDED). Both move from `m8-analytics-history-exports-tools`.

## Impact

- `crates/oosst-core/src/metrics/`: `MetricParams` gets the three modes. The `core.timing` and `core.position` analyzers and the 10a0 window use them. A new function computes the centres of each shot. A new `stats` function computes the correlation.
- `crates/oosst-wasm`: a `correlation_json` export.
- `crates/oosst-station/src/session_actor/shots.rs`: metrics from the session settings and the new centres.
- `crates/oosst-station/src/history/` (`mod.rs`, `recompute.rs`): metrics from the stored session settings and the new centres.
- `web/src/settingsCoverage.test.ts`: a new reason for the `metrics.*` exemptions.
- `oosst-spec/docs/11` §2.1–§2.3, §5, §7.
- `openspec/changes/m8-analytics-history-exports-tools`: its `metrics` delta loses FR-MET-002 and FR-MET-006.
- Saved sessions keep their stored metric values until a read or a recompute. History recomputes metrics on read, so a session saved with non-default modes shows values for those modes. No data migration.
