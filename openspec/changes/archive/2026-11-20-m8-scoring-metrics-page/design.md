# Design

## Context

`SettingsForm` renders a group of `SETTINGS_FORM_GROUPS` (`settingFields.ts`) and patches `/api/v1/settings/app`. The History views read `analysis.*` with `defaultAt` (the schema default). The station reads `metrics.*` from the session settings when it calculates the metrics (FR-MET-002).

## Decisions

1. **Form groups.** Add `metrics` and `analysis` to `SETTINGS_FORM_GROUPS`. The Settings page shows them in a "Scoring and metrics" band. `metrics.release_quality_weights` is an object; its numeric leaves are separate fields.
2. **App settings store.** `appSettings.ts` is an external store (like `equipment.ts`): `loadAppSettings()` reads once, `publishAppSettings(settings)` sets the value, `useAppSetting<T>(path)` reads with the schema default as fallback (A3: no new literal). `SettingsForm` publishes the answer of each read and each apply.
3. **History.** `AnalysisCharts`, `SessionStats` and `ScopeGraphs` use `useAppSetting` for the `analysis.*` keys. A change on the Settings page reaches an open History view without a reload.
4. **Coverage.** The `metrics.*` and `analysis.*` keys move out of `SETTING_EXEMPTIONS`; the test then requires a control for each.

## Risks / Trade-offs

- A session keeps the `metrics.*` values of its start. The form hint says that a change applies to the next session and to a History recompute.
