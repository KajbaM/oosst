## ADDED Requirements

### Requirement: FR-MET-011 Metric selection presets and reset
The metric selection SHALL have "Reset to default" and the presets Aiming, Shot release and Scoring. The core SHALL define the default selection and each preset set once, from registry keys, and the UI SHALL read them through `oosst-wasm` only.

Priority: S (Should) · Milestone: M9 · Ref: 11 §2.6

#### Scenario: Preset sets come from the core
- **WHEN** the core registry test reads the default selection and the three presets (`crates/oosst-core/src/metrics/registry_tests.rs`)
- **THEN** the default is the registry keys with `default_visible`, each preset key is a registry key, each preset has at least five keys, and `metric_presets_json` gives the same sets

#### Scenario: Apply a preset
- **WHEN** the user selects the preset "Shot release" in "Metrics and graphs" (`web/src/AnalysisOptions.test.tsx`)
- **THEN** the visible metrics are the keys of that preset in registry order, the selected shot metrics and the metric averages change at once, and the graphs and the control window do not change

#### Scenario: Custom selection
- **WHEN** the user applies the preset "Aiming" and then clears one metric
- **THEN** the preset select shows "Custom", and the selection is stored in `oosst.v1.view.analysis.preferences`

#### Scenario: Reset to default
- **WHEN** the user has changed the control window, the metrics, the graphs and the "Raw diagnostic metrics" switch, and selects "Reset to default" (`web/e2e/history.spec.ts`)
- **THEN** each value of the panel is the core default, the preset select shows "Default", and the value stays after a reload
