# Design

## Context

See `proposal.md` for the reason.

Current state:

- `oosst_core::session_stats::session_statistics(shots, rows, options)` returns totals, score summary, ring counts, decimal buckets, `series` (totals, MPI, MR, ES), the score `trend`, session `metrics` aggregates, `group` (`GroupAnalysis` with `mec_r`, `ef_shots`, `mpi_off_mm`, `mpi_dir_deg`, `avg_int`) and `trace_group`. WASM: `session_statistics_json`.
- `web/src/SessionStats.tsx` shows a dashboard, ring and decimal bars, a score trend chart and the series table. History passes `statisticsShots(...)` and the metric rows.
- `m8-trace-overlays` keeps the ticked shots in History state.

## Goals / Non-Goals

**Goals:**

- Every aggregate and trend in the core (A2).
- One scope control that filters the shots before the core call, so every value of the panel uses the same scope.

## Decisions

1. **Per-series and per-phase aggregates.** `SeriesStats` gets `ring_counts` and `metrics: Vec<MetricAggregate>`, from the same helpers as the session values. A new `phases: Vec<PhaseStats>` groups the shots by `run` (the engine run is the phase occurrence, docs/12). `PhaseStats` has `run`, the shot count, totals, average, inner tens, ring counts and metric aggregates.

2. **Metric trend.** `session_stats::metric_trend(points: &[(u32, Option<f64>)], window) -> MetricTrend { window, points: [{number, value, moving_avg, cumulative_avg}], first_half_mean, second_half_mean }`. It uses the trend rules of docs/11 §4 (trailing window, fewer values at the start, first and last ⌊n/2⌋). Shots without a value are left out. WASM: `metric_trend_json(points_json, window)`. The score trend keeps its own code path.

3. **Scope in the web.** `web/src/statsScope.ts` turns the scope choice (`session`, `series:<run>|<kind>|<index>`, `phase:<run>`, `ticked`) into the shot subset, with the series and phase lists for the select. `SessionStats` gets `scope` props from History. The ticked shots come from the History compare state.

4. **Info panel fields.** The dashboard shows the docs/11 §4 list in a definition list, with `--` for a `null` value. Values that need metric rows (`ef_trace`, aim stability, aim accuracy) come from `trace_group`.

5. **Metric trend chart.** The trend chart gets a metric select (the score and the registered metrics). For a metric it calls `metric_trend_json` with `analysis.moving_average_window` of the client settings (A3). Series boundaries are the vertical lines of the score trend.

6. **No new ADR.**

## Risks / Trade-offs

- [The statistics JSON grows] → The phase and series entries add a few hundred values per session.
- [The change can pass 800 lines] → The metric trend chart (decision 5) is separable.

## Migration Plan

None. New JSON fields only.
