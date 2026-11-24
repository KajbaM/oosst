# Proposal

## Why

94 requirements still have the migration placeholder scenario ("the result satisfies the requirement text above"), so they cannot be checked (spec-consolidation phase 2, NFR-MAIN-005). This batch replaces the placeholders of the `shot-detection`, `nfr-accuracy`, `nfr-latency` and `nfr-performance` capabilities with concrete scenarios that the existing tests, code and CI show. The scenarios use the thresholds that the tests check.

## What Changes

- Concrete requirement text and scenarios for FR-SHOT-001, FR-SHOT-002, FR-SHOT-003, FR-SHOT-004, FR-SHOT-006, FR-SHOT-007, FR-SHOT-008, FR-SHOT-009, FR-SHOT-013, NFR-ACC-001, NFR-ACC-002, NFR-ACC-004, NFR-ACC-005, NFR-ACC-006, NFR-ACC-007, NFR-LAT-006, NFR-PERF-001, NFR-PERF-002 and NFR-PERF-005. The placeholder scenario keeps its name (an OpenSpec MODIFIED block cannot drop a scenario) with concrete WHEN and THEN lines.
- Some requirements have parts that only real devices, recorded datasets or the reference hardware can show. Their scenarios cover the parts that a test checks. The other parts stay in `openspec/GAPS.md` ("Gaps that need hardware"):
  - NFR-ACC-001: the scenarios use simulator data. No golden dataset exists in `testdata/golden`.
  - NFR-ACC-005: the scenario checks the session engine with an injected clock. No test measures the timer of the running station.
  - NFR-ACC-006, NFR-ACC-007: the scenarios use the synthetic corpus and the simulator. The recall and rejection rates on recorded datasets and in live fire are not measured.
  - NFR-PERF-001: the scenario uses the simulated camera in the nightly soak. A real camera on the reference laptop is not tested.
  - NFR-PERF-002: the budget gate runs in the nightly workflow. `T_REF_CALIB_US` is an estimate (`21` A-PERF-1), and `GAPS.md` records the budget as not met (marginal) on the development machine.
  - NFR-PERF-005: the browser test runs on the CI machine, not on the reference laptop. No test measures a 2019-class tablet.
- FR-SHOT-008 records the current rule of `21` Q-SHOT-6: the station rejects a shot without a position with `not_aiming`, because the session cannot store `unscored` shots yet.
- These requirements keep their placeholder, because no test checks them:
  - NFR-ACC-003: no test checks the detection over the 60–250 px range, and no test checks the camera calibration warning outside the range. A core test and a web test check only the range classes of the lens tool (FR-TOOL-004).
  - NFR-LAT-001: the station measures the capture latency (`lat_capture_ms`), but no test checks the 10 ms and 25 ms limits, and the arrival latency is not measured (`lat_arrival_ms` is `null`).
  - NFR-LAT-002: the client measures the end-to-end latency with ping/pong (FR-NET-005), but no test checks the 50 ms and 120 ms limits.
  - NFR-LAT-003: the station asks for periods of 256 frames at 48 kHz, but no test measures the input buffering.
  - NFR-LAT-004: FR-SHOT-006 gives the decision rule, but no test measures the time from `t_shot` to `shot.created` at a client.
  - NFR-LAT-005: no test measures the time from a command to the state at all clients.
  - NFR-PERF-003: the station reports `cpu_pct`, but no test checks the 35 % limit.
  - NFR-PERF-004: the soak checks the growth of the resident memory (< 50 MB, NFR-REL-002), but no test checks the 300 MB limit.
  - NFR-PERF-006: no test measures the time from the station start to "ready".
  - NFR-PERF-007: no test opens a 90-minute session in Replay.
  - NFR-PERF-008: no test checks the gzip size of the WASM bundle or the UI load time.
- `LIMIT` in `xtask/src/placeholders.rs` goes from 94 to 75.

No behaviour change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `shot-detection`, `nfr-accuracy`, `nfr-latency`, `nfr-performance`: the requirements above (MODIFIED).

## Impact

- `openspec/specs/` (after the archive) and `xtask/src/placeholders.rs`. No code change.
- Tests added at the archive (2026-11-24): the ignored AT-SHOT-06 test with 8 taps (`crates/oosst-core/src/wizard/tests_tap.rs`, `testdata/scenarios/cal_taps_8.json`) shows that the offset is 12.63 ms, outside 12.0 ± 0.5 ms (`openspec/GAPS.md`). `crates/oosst-station/tests/simulator_pipeline.rs` now requires the exact score away from 0.1 boundaries (docs/19 §3.3).
