## MODIFIED Requirements

### Requirement: FR-DET-014 Live results and counters per detection method
Settings → Detection methods SHALL show, for each detector, a live result (centre, radius, confidence, time) and how often it ran, found the disc and gave the result. It SHALL show the rejection counters by reason. The station SHALL report the counters of the fused detector and of the tracker gates.

Priority: S (Should) · Milestone: M6 · Ref: 13 §7.3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station performance data reports 200 detection calls with 640 µs per call, D1 that ran in 200 calls at 210 µs, D3 that ran in 20 calls at 1500 µs, and 80 % of the new frames that fail the confidence gate (`web/e2e/live.spec.ts`)
- **THEN** the Detection cost panel shows "Measured with cascade D1/D3 → D2 over 200 detection calls" and "640 µs per call", D1 "100 %" and "210 µs", D3 "10 %" and "1.50 ms", no D4 row, and the warning "80 % of frames fail"

#### Scenario: Station detection snapshot
- **WHEN** the station runs its detector 4 times with `cascade_refine` false (`crates/oosst-station/src/camera/platform.rs`)
- **THEN** the snapshot shows 4 calls and 4 fused results, D1 with 4 runs, 4 uses and a mean time above 0, D2 and D3 with 0 runs, D2 available and D4 not available

#### Scenario: Counters per method and per reason
- **WHEN** the fused detector and the tracker gates run (`crates/oosst-core/src/vision/fusion_config_tests.rs`, `crates/oosst-core/src/vision/tracker_tests.rs`)
- **THEN** 3 cascade calls count D1 3 runs and 0 hits, D3 3 runs, hits and uses, and a mean time of 10 µs for each 10 µs tick, the counters reset and restore, and the tracker counts rejections by confidence, radius, jump and no candidate

#### Scenario: Live result of each method
- **WHEN** the fused detector runs a cascade in which D1 finds the disc in two calls, then only D3 finds it, then no method finds it (`crates/oosst-core/src/vision/fusion_config_tests.rs`), and the station makes a snapshot of 4 calls with D1 only (`crates/oosst-station/src/camera/platform.rs`)
- **THEN** each method has the selected candidate of its newest run and the number of calls since that run, a run without a disc has no candidate, a method that did not run has no result, a reset removes the results, and the snapshot of a disc at (48, 48) with the radius 20 px shows this result for D1 within 0.5 px

#### Scenario: Live results and rejection rates on the page
- **WHEN** the performance data has a D1 run without a disc, a D2 result of the last call, a D3 result that is 12 calls old, and the tracker counters (`web/e2e/live.spec.ts`)
- **THEN** D1 shows "No disc", D2 shows its centre, radius and confidence, D3 shows its result with "12 calls ago", and the tracking diagnostics show the rate of valid frames and the rejection rates for no disc, confidence, radius and jump
