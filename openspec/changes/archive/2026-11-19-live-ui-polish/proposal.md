## Why

The live, replay and settings views miss several M5 and M6 items. These items need no new station subsystems. They block E2E-17 and the settings coverage rule (A11).

## What Changes

- Rubber-band zoom and smooth zoom (FR-LIVE-001, FR-PAR-003).
- Trace smoothing and the on-target glow (FR-LIVE-002).
- Custom colour intervals and the CVD palette (FR-PAR-002, E2E-17).
- The 5 s scrolling envelope plot on the Microphone page (FR-SHOT-013).
- Metric averages and per-series group statistics in the end-of-session summary (FR-SES-004).
- Trace group values in session statistics (FR-MET-004).
- UI controls for simulator fault and noise injection (FR-SIM-003).
- The F11 full-screen shortcut (FR-UI-003). Ctrl+P stays with the PDF report in M8.
- Move every user-visible string to the `en` catalogue in `web/src/i18n.ts`, and add a check against inline strings (FR-UI-005).
- Replay locked to the running session with a Browse switch, and scope filters (FR-REP-001).
- The settings coverage test (FR-SET-001).

Out of scope:
- Timeline lanes, overlay compare and session timeline transport (M8).
- FR-SCO-010 "full display and scope modes": the requirement text is not precise enough to test. Add an entry to `docs/21` instead.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `live-view`: FR-LIVE-001, FR-LIVE-002.
- `analysis-parity`: FR-PAR-002, FR-PAR-003.
- `shot-detection`: FR-SHOT-013.
- `sessions`: FR-SES-004.
- `metrics`: FR-MET-004.
- `simulator`: FR-SIM-003.
- `ui-general`: FR-UI-003, FR-UI-005.
- `replay`: FR-REP-001.
- `settings`: FR-SET-001.

## Impact

- `web/src`: `TargetView.tsx`, `zoom.ts`, `targetRenderer.ts`, `displayPreferences.ts`, `AudioSettings.tsx`, `SessionRuntime.tsx`, `SessionStats.tsx`, `HistoryView.tsx`, `shortcuts.ts`, i18n catalogue.
- `crates/oosst-wasm`: expose trace smoothing and trace group values if they are not exposed.
- Station: none, except existing endpoints.
