# Proposal: live-metric-settings

## Why

The live values of the Live view used the schema defaults of the metric settings, and the shot rows use the settings of the session. With another S2 window, speed smoothing, aiming zone or aiming gap, the same shot had one value in the live panel and another value in the shot table (`openspec/GAPS.md`). Also, a metric setting that changed during a session changed the live values of the later shots, but a History read used the settings of the session start. The settings form says that a change applies to the next session.

## What Changes

- A session keeps the metric settings of its creation (`MetricSettings`: the `metrics.*` group and `trace.trace_gap_ms`). The live shot rows, the metrics patch and the jobs use them (FR-MET-002).
- The session snapshot has the field `metric_settings` (docs/17 §3.4).
- The core reads the metric parameters from a settings document (`MetricParams::from_settings_json`), and `oosst-wasm` has `LiveTrace.set_metric_settings_json`. The client gives the settings of the session to the live trace, or the station settings when there is no session.

## Capabilities

### Modified Capabilities

- `metrics`: FR-MET-002.

## Impact

- `oosst-core`, `oosst-wasm`, the session actor, `web/src/App.tsx`, `web/src/appSettings.ts` and `web/src/types.ts`.
- The snapshot field is optional: an older stored session does not have it, and an older client ignores it. No migration is necessary.
- docs/11 §1 and §2.6, docs/17 §3.4 and `openspec/GAPS.md`: this change also closes the item about the kept samples after a larger control time.
