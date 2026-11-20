# Proposal

## Why

The station calculates the shot metrics with the `metrics.*` settings, and the History charts use the `analysis.*` settings, but the Settings page has no control for these keys (docs/13 §7.4, FR-SET-006). The settings coverage test lists them as gaps. This change adds the "Scoring and metrics" part of FR-SET-006. The "Trace and display" part (theme, shot marker, trace heading) follows in `m8-display-page` with FR-UI-006.

## What Changes

- Two generic settings forms on the Settings page: "Metrics" (`metrics.control_time_ms`, `metrics.followthrough_ms`, `metrics.aiming_zone`, `metrics.da_mode`, `metrics.ten_a_center`, `metrics.s2_window_ms`, `metrics.speed_smoothing_ms`, `metrics.release_quality_weights.*`) and "Analysis" (`analysis.min_n_correlation`, `analysis.moving_average_window`, `analysis.aiming_time_bucket_s`, `analysis.probability.*`).
- A small app settings store in the web (`appSettings.ts`): one read of `GET /api/v1/settings/app`, updated after each apply of a settings form. `useAppSetting(path)` gives the station value, or the schema default before the read.
- History reads the `analysis.*` values from the store instead of the schema defaults (Charts, the statistics trend, the scope graphs probability).
- The keys leave the exemption list of `settingsCoverage.test.ts`.
- FR-SET-006 stays in the umbrella; its scenarios get the concrete "Scoring and metrics" cases.

Requirement ids: FR-SET-006 (Scoring and metrics part).

Out of scope:
- The History control time stays the per-client view setting `analysis.preferences.control_ms` (docs/13 §1.1). Its default is the schema default.
- Theme, shot marker, trace heading and the other "Trace and display" controls.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None in this change. The umbrella delta spec `settings` gets concrete scenarios for FR-SET-006.

## Impact

- `web/src/`: `settingFields.ts` (two form groups), `appSettings.ts` (new), `SettingsForm.tsx` (publish after apply), `AnalysisCharts.tsx`, `SessionStats.tsx`, `ScopeGraphs.tsx`, the Settings page, i18n, `settingsCoverage.test.ts`, Vitest and Playwright tests.
- `oosst-spec/docs/13` §7.4. No station or core change.
