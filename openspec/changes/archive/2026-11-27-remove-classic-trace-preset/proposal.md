# Proposal

## Why

The project owner decided Q-UX-2 on 2026-11-27 (`oosst-spec/docs/21`): "OOSST default" is the only trace colour preset. The "classic" preset (blue from −0.2 s, red after the shot) is redundant. A user who wants other bands can make them with the custom colour intervals.

## What Changes

- **BREAKING** The core has one time-colour preset, "OOSST default". The `classic` flag goes from the core colour, render and replay functions and from their WASM exports.
- **BREAKING** The setting `display.trace_color_preset` accepts `oosst_default` and `custom` only. A stored `classic`, or a legacy value that ends in `_classic`, loads as `oosst_default`. The station saves `oosst_default` from then on and logs the migration (A10, A12).
- The client view setting `oosst.v1.view.live.trace_palette` accepts `oosst` and `custom`. A stored `classic` reads as the station default.
- The "Trace colors" select of the target view has no "Time · classic" option. The C key cycles the colour choices without `classic`.
- The tests that check the classic preset change to check the removal: the select has no `classic` option, and a stored `classic` value falls back to "OOSST default". The project owner approved this change of tests through the Q-UX-2 decision.
- Docs: `03`, `13` §1 and §10.2, `19` E2E-17, appendix A and `21` Q-UX-2 (status Closed).

Requirement ids: FR-PAR-002, NFR-MAIN-007 (old stored setting), E2E-17 (`19`).

Out of scope:
- The colour-vision-safe palette (`display.palette`) and the custom colour intervals (FR-PAR-002 custom scenario). They do not change.
- The other "classic" features: the classic shot-table columns (FR-LIVE-003), the classic metrics (FR-MET-001), the classic control window and the auto-replay (FR-PAR-001).
- The frozen snapshots `04`, `05` and `traceability.md`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `analysis-parity`: FR-PAR-002 has one preset. The "Classic preset" scenario changes to the fallback of a stored `classic` value.
- `nfr-maintainability`: the "Old stored setting" scenario of NFR-MAIN-007 reads the legacy value as `oosst_default`.

## Impact

- `crates/oosst-core`: `time_colors.rs`, `display.rs`, `trace.rs`, `settings/analysis.rs`, `settings/tests.rs`.
- `crates/oosst-wasm/src/lib.rs`: `render_json`, `replay_json`, `render_styled_json` and `preset_trace_colors_json` lose the `classic` argument.
- `crates/oosst-station`: the migration log entry when the settings load.
- `web/src`: `displayPreferences.ts`, `TargetView.tsx`, `App.tsx`, `HistoryView.tsx`, `recordedShot.ts`, `recordedEpisode.ts`, `coach/ShotDrawer.tsx`, `i18n.ts`, the generated settings schema, and the tests `colorCycle.test.ts`, `TraceColorEditor.test.ts`.
- `web/e2e`: `live.spec.ts`, `ui.spec.ts`.
- Docs: `oosst-spec/docs/03`, `13`, `19`, `21`, appendix A.
