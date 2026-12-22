# Tasks: calibration-restore

- [x] 1.1 Test and route: a restore, the camera path, the current values, and each refusal. Verify: `cargo test -p oosst-station fr_cal_015_restore`.
- [x] 1.2 The button on the calibration page. Verify: `npx playwright test calibrationProfiles.spec.ts`.
- [x] 1.3 Update docs/10, docs/17, the user guide and `openspec/GAPS.md`. Verify: `cargo test -p oosst-station fr_net_008` and `cargo xtask links`.
