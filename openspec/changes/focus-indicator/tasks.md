# Tasks: focus-indicator

- [x] 1.1 Measure soft edges and the focus value in the core, with the measurement times. Verify: the tests `fr_cal_003_*` of `crates/oosst-core/src/vision/quality.rs` pass.
- [x] 1.2 Use the measurement in the vision thread. Verify: `crates/oosst-station/tests/image_quality.rs` passes.
- [x] 1.3 Add the focus bar to the camera preview and to the wizard step. Verify: `web/src/FocusMeter.test.tsx`, `web/e2e/cameraPreview.spec.ts` and the FR-CAL-003 test of `web/e2e/wizard.spec.ts` pass.
- [x] 1.4 Describe the bar in the design documents and in the user guide. Verify: `cargo xtask links` passes.
