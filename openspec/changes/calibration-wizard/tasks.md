# Tasks

Each numbered group is one pull request of at most about 800 changed lines. Start after `calibration-versions` and `vision-station-wiring` group 1.

## 1. Simulator (FR-SIM-001)

- [x] 1.1 Add tests for rotated frames and ring numbers. Verify: `fr_sim_001_rotation_is_rendered` and `fr_sim_001_ring_numbers_are_drawn` fail first.
- [x] 1.2 Allow rotate 90, 180 and 270, and draw ring numbers. Verify: tests 1.1 pass. Update docs/21 Q-SIM-2.
- [x] 1.3 Add scripted scenarios for a horizontal sweep, a vertical sweep, taps and calibration shots, with truth values. Verify: scenario load test.

## 2. Wizard core and orientation (FR-CAL-007, FR-CAL-002)

- [x] 2.1 Add the core wizard state machine with step order and single-step runs. Verify: `fr_cal_007_wizard_chains_the_steps`.
- [x] 2.2 Add the orientation step. Verify: `fr_cal_002_wizard_detects_a_mirrored_axis` and `fr_cal_002_wizard_detects_a_rotation` with simulated sweeps.
- [x] 2.3 Add station REST endpoints to start the wizard (chain or one step), read its state, accept, retry or skip a step, and stop it. The session actor owns the wizard and feeds it session samples; with no active session, start a session from the `quick_zero_then_free` preset; during a session, enter a calibration phase. Store each accepted result as a `wizard` version that applies from now, with a session event. In simulator mode store versions only for a non-default library. Verify: station API tests for start without a session, start during a session, the orientation step with the `cal_right_up` scenario, and the simulator storage rule.

## 3. Scale lock and roll (FR-CAL-004, FR-CAL-005)

- [x] 3.1 Add the scale-lock step with the IQR report and the 2 % warning. Verify: `fr_cal_004_*` tests.
- [x] 3.2 Add the roll step with vertical verification. Verify: AT-CAL-08 through the station with the sweep scenario.

## 4. Tap test (FR-CAL-006)

- [ ] 4.1 Add video onset per tap with interpolation. Verify: core test with a synthetic tap at a known time.
- [ ] 4.2 Add the tap-test step with the acceptance rule. Verify: `fr_cal_006_tap_test_accepts_a_consistent_offset` and `fr_cal_006_tap_test_rejects_inconsistent_taps`.

## 5. MPI zero (FR-CAL-010)

- [ ] 5.1 Add the MPI zero step with calibration shots and exclusion. Verify: AT-CAL-06 through the station and `fr_cal_010_calibration_shots_are_excluded`.

## 6. Wizard UI

- [ ] 6.1 Add the wizard UI with one screen per step and a placeholder image-quality screen. Verify: one Playwright test per step, and E2E-06 passes against the simulator.

## 7. Verification

- [ ] 7.1 Run `cargo xtask ci`, `npm --prefix web test` and `npm --prefix web run e2e`. Verify: all pass.
- [ ] 7.2 Run `openspec validate --all --strict`. Verify: it passes.
