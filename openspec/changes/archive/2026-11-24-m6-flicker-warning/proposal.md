# Proposal

## Why

FR-PAR-011 asks to expose the camera power-line-frequency control and to warn about flickering light (docs/06 §5.3). The generic camera control panel already shows the control (`web/e2e/devices.spec.ts` sets "Power Line Frequency" to 60 Hz), but nothing detected the flicker (`openspec/GAPS.md`).

## What Changes

- `oosst-core::vision::flicker`: a detector that correlates the frame means of the last 2 s with 100 Hz and 120 Hz at the frame times, and a subsampled frame mean.
- The camera vision worker feeds the detector and publishes the report every 25 frames in the camera performance (`flicker`).
- Setting `ui.footer.flicker_warn_pct` (default 2 %). Appendix A and the footer settings form list it.
- The readiness camera item is `warn` with flickering light. The camera performance line and the readiness checklist show the warning with the next step.
- The simulator lighting has `flicker_hz` and `flicker_amplitude` (extension) for the tests.
- `docs/06` §5.3 and `docs/21` A-FLK-1 record the method and the limit.
- Concrete scenarios replace the placeholder of FR-PAR-011. `LIMIT` in `xtask/src/placeholders.rs` goes down by 1.

## Capabilities

### Modified Capabilities

- `analysis-parity`: FR-PAR-011.

## Impact

Core (`vision/flicker.rs`, `settings/analysis.rs`, `simulator/`), station (`camera.rs`, `camera/platform.rs`, `readiness_api.rs`), web (`CameraSettings.tsx`, `readiness.ts`, `types.ts`, `settingFields.ts`, `i18n.ts`), schema, appendix A, docs/06, docs/21.
