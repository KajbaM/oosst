# Tasks: wizard-device-check

- [x] 1.1 Core tests of the device check, the retry and the teach step, then the two steps. Verify: `cargo test -p oosst-core wizard`.
- [x] 1.2 The station measures the frame rate, the flicker and the exposure controls. Verify: `cargo test -p oosst-station --test calibration_wizard fr_cal_007` and `cargo test -p oosst-station wizard_device`.
- [x] 1.3 The wizard page shows the two steps and the summary. Verify: `npx playwright test wizard.spec.ts -g FR-CAL-007`.
- [x] 1.4 Update docs/10, docs/13, docs/17, the user guide and `openspec/GAPS.md`. Verify: `cargo xtask links` and `openspec validate --all --strict`.
