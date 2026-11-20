# Proposal

## Why

History has a statistics panel and per-shot graphs, but no analysis charts across the shots of a scope: no histograms, no correlation scatter, no score by aiming time and no interval versus score. The core has the correlation statistics (`m8-metric-params`, FR-MET-006) but no view uses them. docs/13 §6.3 requires these charts. This change is a slice of `m8-analytics-history-exports-tools` (see its `audit.md`).

## What Changes

- Add a "Charts" panel to History with these charts for the shots of the statistics scope (`m8-session-info`):
  - Histogram of the score or of any metric.
  - Correlation scatter of any metric against any other (default: aiming time against score), with the regression line, Pearson r, the p-value and n from the core. Below the minimum n (`analysis.min_n_correlation`) the chart says that more shots are needed.
  - Score by aiming-time bucket (`analysis.aiming_time_bucket_s`).
  - Time between shots against score (the scatter with x = `interval_s`).
- Add the core functions for the histogram bins and the bucket means, with WASM exports.
- Move FR-REP-006 out of the umbrella delta spec `replay`.

Requirement ids: FR-REP-006 (with the UI of FR-MET-006).

Out of scope:
- The scope graph tabs (FR-PAR-005) and Compare with model (FR-PAR-006).
- PNG/SVG export of the charts (`m8-exports`).
- Alt+1…9 tab shortcuts. They come with the scope graph tabs.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `replay`: FR-REP-006 (ADDED).

## Impact

- `crates/oosst-core/src/metrics/stats.rs`: `histogram` and `bucket_means`. `crates/oosst-wasm`: `histogram_json`, `bucket_means_json`.
- `web/src/`: `AnalysisCharts.tsx` and a chart data module, the History panel, the settings coverage of `analysis.min_n_correlation` and `analysis.aiming_time_bucket_s` (now read), i18n, Vitest and Playwright tests.
- `oosst-spec/docs/11` §5 and `docs/13` §6.3.
