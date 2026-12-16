## Why
The "Metrics and graphs" panel (`web/src/AnalysisOptions.tsx`, in the Statistics tab of the Live side panel and on the History session page) lets the user select the visible shot metrics from 39 registry metrics. The selection drives "Selected shot metrics", the statistics and the compare panel. (The shot table has its own columns, `live.columns`.) It has no "Reset to default", and the user must tick each metric one by one. The project owner asked on 2026-12-16 for "Reset to default" and for presets: aiming, shot release and scoring.

## What Changes
- New requirement FR-MET-011: metric selection presets and reset.
- The core defines the default selection and the three presets once, with the metric registry (A2, A3). `oosst-wasm` gives them to the UI (`metric_presets_json`). The UI has no metric list of its own.
  - Default: the registry metrics with `default_visible` (`aiming_time_s`, `p10_0`, `p10a0`, `s1_mm_s`, `aap_dev_mm`). No change.
  - Aiming (docs/11 §2, §3.1): `aiming_time_s`, `p10_0`, `p10a0`, `p10_5`, `s1_mm_s`, `l_mm`, `hold_mr_mm`, `hold_sd_mm`, `hold_ratio_pct`, `settling`.
  - Shot release (docs/11 §2.5, §3.2): `s2_mm_s`, `l250_mm`, `rel_v_mm_s`, `rel_a_mm_s2`, `rel_dir_deg`, `rel_inward`, `coord_slope_mm_s`, `release_quality`, `followthrough_mm`, `ft_speed_mm_s`.
  - Scoring (docs/11 §2.3, §2.4, §3.2): `da_mm`, `dir_deg`, `aap_dev_mm`, `aap_off_mm`, `shift_best_ms`, `shift_best_tenths`, `interval_s`.
- The panel has a preset select (Default, Aiming, Shot release, Scoring, and Custom when the selection is none of them) and a "Reset to default" button. "Reset to default" sets all values of the panel to the core defaults: the control window, the metrics, the graphs and the "Raw diagnostic metrics" switch. (`ui-control-style` removed the group and timing statistics switches.)
- A preset sets the visible metrics only. A change of one metric shows "Custom".
- The selection stays a view setting of the browser (`oosst.v1.view.analysis.preferences`, FR-UI-002).
- Update docs/design 11 §2.6 and 13 (the panel).

Out of scope: the fixed metric tiles of the Live side panel (`web/src/LivePanel.tsx`), presets for the graphs, and user-defined presets (docs/21 Q-MET-6).

## Impact
Requirements: FR-MET-011 (new). Code: `oosst-core::metrics::registry` (preset sets), `oosst-wasm` (`metric_presets_json`), `web/src/AnalysisOptions.tsx`, `web/src/analysisPreferences.ts`. No change to the station, the protocol or the stored data.
