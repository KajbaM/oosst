# Proposal

## Why

The History statistics dashboard shows session-level values only. The core computes metric aggregates for the session but not per series, the series rows have no ring counts, there is no split by phase, the trend covers the score only, and the dashboard has no scope choice. Some docs/11 §4 group values (`mec_r`, `ef_shots`, `mpi_off`, `mpi_dir`, `avg_int`) exist in the core but are not shown. This change is a slice of `m8-analytics-history-exports-tools` (see its `audit.md`).

## What Changes

- Core: add ring counts and the mean and SD of each metric to each series of `session_statistics`. Add the same values for each phase (engine run). Add a trend of any metric versus the shot number (moving average, first-half and second-half means).
- Web: make the statistics dashboard the session info panel of docs/11 §4, with a scope choice: session, a series, a phase, or the ticked shots of the compare (`m8-trace-overlays`). Show every §4 value of the scope, including MEC, `ef_shots`, MPI offset and direction, and the integer average.
- Web: add per-series and per-phase metric columns (the means of the visible metrics) and ring counts, and a "metric versus shot number" chart with the metric choice.
- Move FR-MET-005, FR-MET-007 and FR-PAR-007 out of the umbrella delta specs.

Requirement ids: FR-MET-005, FR-MET-007, FR-PAR-007.

Out of scope:
- The analysis charts of FR-REP-006 (histograms, correlation scatter, score by aiming time). They go to `m8-analysis-charts`.
- The scope graphs (FR-PAR-005) and Compare with model (FR-PAR-006).
- Scopes across sessions (history, FR-HIST-*).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `metrics`: FR-MET-005 (ADDED), FR-MET-007 (ADDED).
- `analysis-parity`: FR-PAR-007 (ADDED).

## Impact

- `crates/oosst-core/src/session_stats.rs`: series and phase metric aggregates, ring counts per series and phase, `metric_trend`. `crates/oosst-wasm`: `metric_trend_json`.
- `web/src/SessionStats.tsx` and a small scope module: the scope choice, the §4 fields, the series and phase tables, the metric trend chart. i18n strings, Vitest and Playwright tests.
- `oosst-spec/docs/11` §4 and §5, `docs/13` §6.3.
