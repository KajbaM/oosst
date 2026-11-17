# Tasks

One pull request.

## 1. Diagnosis

- [x] 1.1 Find the rejection reason of the missing shot. Verify: the session sound events show `not_aiming` with "Need 300 ms of continuous tracking before trigger", and `/api/v1/simulator` shows late frames in the failing runs.
- [x] 1.2 Find the source of the late frames. Verify: a temporary render timer in the simulated camera shows 2.7 ms per frame during the hold and up to 23 ms while the aim moves fast, against a 10 ms frame period.

## 2. Test fix

- [x] 2.1 Make the MPI zero test use the `cal_shots` scenario at 50 fps and 320×240 px. Keep every assertion and tolerance. Verify: with 11 busy CPU loops, 10 of 10 runs pass with 0 late frames (before: 5 of 24 runs failed).

## 3. Verification

- [x] 3.1 Run `cargo test -q -p oosst-station --test calibration_wizard fr_cal_010_at_cal_06` 10 times in a row on an idle machine. Verify: 10 of 10 pass.
- [x] 3.2 Run `cargo xtask ci`. Verify: it passes.
- [x] 3.3 Run `npm --prefix web test`. Verify: it passes.
- [x] 3.4 Run `openspec validate --all --strict`. Verify: it passes.
