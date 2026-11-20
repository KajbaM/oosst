# Design

## Context

See `proposal.md` for the reason.

- `metrics::correlation` and `correlation_json` exist (`m8-metric-params`).
- History holds the metric rows of the session and, after `m8-session-info`, the statistics scope in `SessionStats`.
- Charts use uPlot (`AnalysisGraphs.tsx`, `SessionStats.tsx`).

## Goals / Non-Goals

**Goals:**

- Every number on a chart comes from the core (A2): bins, bucket means, r, slope, p.

## Decisions

1. **Core binning.** `stats::histogram(values, bins) -> [{from, to, count}]`: equal-width bins from the minimum to the maximum; the last bin includes the maximum; one bin of width 1 when all values are equal; non-finite values are left out. `stats::bucket_means(pairs, width) -> [{from, to, n, mean}]`: buckets [k·w, (k+1)·w) for the x value, only non-empty buckets, in x order. WASM: `histogram_json(values_json, bins)` and `bucket_means_json(pairs_json, width)`.

2. **Scope.** The Charts panel uses the same scope as the statistics panel. `SessionStats` lifts its scope value to History through an `onScope` callback, so the Charts panel gets the scoped shots. The score is `score_tenths / 10`.

3. **Charts.** `web/src/AnalysisCharts.tsx` has a chart select (histogram, correlation, score by aiming time, time between shots) and the value selects. The scatter draws the regression line from the core slope and intercept. `web/src/chartData.ts` builds the value pairs from the shots and the metric rows (pure, tested). The chart settings `analysis.min_n_correlation` and `analysis.aiming_time_bucket_s` come from the schema defaults (A3). The Settings page has no control for them yet (FR-SET-006), so their settings coverage stays `gap`.

4. **No new ADR.**

## Risks / Trade-offs

- [The histogram bin count] → A fixed 10 bins (fewer for fewer than 10 values: ⌈√n⌉). It is a display choice, recorded in docs/11 §5.

## Migration Plan

None.
