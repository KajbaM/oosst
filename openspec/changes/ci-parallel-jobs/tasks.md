## 1. Workflow

- [x] 1.1 Split the test job into `checks`, `rust-tests`, `build` and `e2e`, with the required checks `test (…)` as the collector
- [x] 1.2 Save the build caches only on `main`
- [x] 1.3 Add `cargo xtask ci checks|tests`, `OOSST_E2E_PART` and `OOSST_E2E_STATION`

## 2. Slow tests

- [x] 2.1 Run the replay and recording tests at the same time, with one shared recording

## 3. Tests that run at the same time

- [x] 3.1 Start one station for each Playwright worker
- [x] 3.2 `FR-SET-013` (phone): scroll and measure in one step, because late camera values move the control

## 4. Result in CI

- [x] 4.1 Compare the step times of the first runs after the merge with the estimate in the proposal
  - Result (2026-12-25, #459, #461 and #462, with the build cache of `main`). The table shows the longest path of the jobs. A stack of many pull requests also waits for free runners: 32 pull requests at the same time took 52 min for one pull request.

    | System | Before | Estimate | Measured |
    |---|---|---|---|
    | Ubuntu | 53 min | 13 min | 13 min (`rust-tests` 12.5 to 13.8 min; `build` and `e2e` 12 to 13 min) |
    | Windows | 56 min | 17 min | 19 min (`rust-tests` 18.5 to 18.9 min; `build` and `e2e` 14 to 20 min) |
    | Linux arm64 | 24 min | 13 min | 11 to 12.5 min |

  - Without the cache of `main` (#441 to #455), the longest job took 24 to 27 min.
