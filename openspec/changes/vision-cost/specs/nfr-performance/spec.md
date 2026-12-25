## MODIFIED Requirements

### Requirement: NFR-PERF-002 Vision processing per frame (track mode, cascade)
Vision processing per frame in track mode with the cascade, including the MJPEG luma decode, SHALL take p50 ≤ 1.5 ms and p95 ≤ 2.5 ms on the reference laptop. `cargo xtask bench` SHALL check each `08` §9 stage against its budget scaled by the calibration factor, with a margin of 15 % on the p50 budget and no margin on the p95 budget. A faster form of a stage SHALL give bit-identical results.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** `cargo xtask bench` runs `crates/oosst-core/benches/budgets.rs` in release (on demand and in the nightly workflow)
- **THEN** the stage `end_to_end_track` (MJPEG decode + tracker with the cascade) is checked against p50 1.5 ms × 1.15 and p95 2.5 ms, each multiplied by f = t_calib / `T_REF_CALIB_US`, and the command fails and names each stage over its budget

#### Scenario: Other stages
- **WHEN** `cargo xtask bench` runs
- **THEN** it also checks the luma extraction (0.8 ms / 1.5 ms), the track-mode detection (0.5 ms / 1.0 ms), the acquire-mode detection with and without the D3 fallback (2.5 ms / 6 ms) and the gating, prediction and transform (0.05 ms / 0.1 ms), with the same margin on the p50 budget

#### Scenario: Calibration factor
- **WHEN** the calibration kernel takes half of `T_REF_CALIB_US`
- **THEN** each budget is halved, and a p50 above 1.15 × the halved p50 budget or a p95 above the halved p95 budget fails the check with the stage name

#### Scenario: Margin on the p50 budget
- **WHEN** the calibration factor is 1 and the p50 of a stage is 14.9 % above its budget
- **THEN** the check passes, and a p50 15.1 % above its budget or a p95 above its budget fails the check with the stage name

#### Scenario: Fast loops give the same bits
- **WHEN** the unit tests compare the loops of D1, D2 and D3 with the definition for each pixel or sample (`crates/oosst-core/src/vision/binary.rs`, `d1/threshold.rs`, `d2_tests.rs`, `d3_tests.rs`), and `cargo xtask ci` replays the golden datasets
- **THEN** the histogram, the masks, the votes, the edges, the derivatives, the samples and the selected circle are equal in each bit, and no golden result changes

## ADDED Requirements

### Requirement: NFR-PERF-016 Limited time of one detection
The time of one detection SHALL have a limit that is the same for each radius of an expected or fitted circle. D2 SHALL cast no rays when each of their samples is outside the search area. D2 SHALL cast no second set of rays for a free radius above the width plus the height of the search area, because such a circle cannot have the coverage of a valid result.

Priority: M (Must) · Milestone: - · Ref: 08 §4.2

#### Scenario: Straight edge in the search area
- **WHEN** D2 refines a predicted disc of 70 px in a 320×240 frame with a straight light edge at x = 255.5, and the edge points fit a circle with a radius above 10⁶ px (`crates/oosst-core/src/vision/d2_tests.rs`)
- **THEN** the refinement ends in less than 1 s in a debug build, and its result is not valid

#### Scenario: Expected radius that does not fit the area
- **WHEN** a wrong scale gives an expected radius of 10⁴ px, 10⁸ px or 10³⁰⁰ px, and D2 refines a predicted disc in a 160×160 frame with a free and with a held radius
- **THEN** D2 has no result, and all refinements together end in less than 1 s in a debug build
