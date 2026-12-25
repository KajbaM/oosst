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

- [ ] 4.1 Compare the step times of the first runs after the merge with the estimate in the proposal
