# Proposal: window-metrics-smoothing

## Why

The metrics of a brushed time window in History always used the default speed smoothing of 20 ms. The stored metrics of the shot use the setting `metrics.speed_smoothing_ms` of the session. With another value of this setting, the path length and the mean speed of the same window differed from the metric table.

## What Changes

- The core calculates the window metrics with the `metric_settings` of the session. A session without this object uses the schema defaults, as before.

## Capabilities

### Modified Capabilities

- `metrics`: FR-MET-010.

## Impact

- `oosst-wasm`: `window_metrics_json` has one more input, the metric settings.
- `web`: `laneData.ts`, `HistoryView.tsx`.
- docs/13 §6.2.
