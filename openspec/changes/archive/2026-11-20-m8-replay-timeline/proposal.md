# Proposal

## Why

The History shot view has separate uPlot charts for distance, X/Y, speed and aim score. Each chart zooms by itself, the replay playhead is not on the charts, there is no audio lane, and there is no brush selection. docs/13 §6.2 and docs/18 X6 require synchronised lanes from one generic lane component, with a brushed time window and its metrics. This change is a slice of `m8-analytics-history-exports-tools` (see its `audit.md`).

## What Changes

- Add a generic timeline-lane component in the web client. It plots any list of (time, value) series with a label and a unit, optional reference lines and optional markers.
- Show the History shot lanes through it: distance from the centre (ring reference lines with score labels, the shot moment), X/Y, speed and audio envelope (onset and decision markers).
- Synchronise the lanes: one zoom or pan changes the time axis of every lane, and a reset restores the full window. The replay playhead is a line on every lane.
- Add brush selection: a drag on a lane selects a time window. The view shows the window metrics (mean distance, % in 10, mean speed, path length) from the core, and the target highlights the trace in the window.
- Add a core function for the window metrics and its WASM export.
- Add the shot's audio envelope and sound decisions to `GET /api/v1/history/sessions/{id}/shots/{number}`.
- Move FR-EXT-004, FR-REP-003 and FR-MET-010 out of the umbrella delta specs.

Requirement ids: FR-EXT-004, FR-REP-003, FR-MET-010.

Out of scope:
- Lanes in the live view (`LiveGraphs.tsx`) and the Coach shot drawer. They keep their current charts.
- Lanes for future sensor streams. The component accepts them, but no such stream exists.
- The window metrics use the schema default of `metrics.speed_smoothing_ms`, like the live trace metrics (see the `openspec/GAPS.md` item of `m8-metric-params`).
- The session-level charts (score versus time, intervals, shift). They stay as they are.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `replay`: FR-REP-003 (ADDED).
- `extensibility`: FR-EXT-004 (ADDED).
- `metrics`: FR-MET-010 (ADDED).

## Impact

- `crates/oosst-core/src/metrics`: `window_metrics`. `crates/oosst-wasm`: `window_metrics_json`.
- `crates/oosst-station/src/history/mod.rs`: the shot detail gets `audio`.
- `web/src/`: a new `TimelineLanes.tsx` and lane data module; `AnalysisGraphs.tsx` uses the lanes for the per-shot charts; `TargetView.tsx` reports its playhead and draws the brush highlight; `HistoryView.tsx` wiring; i18n strings; Vitest and Playwright tests.
- `oosst-spec/docs/13` §6.2 and `docs/17` (shot detail `audio`).
