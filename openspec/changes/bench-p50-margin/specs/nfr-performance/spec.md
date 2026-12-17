## MODIFIED Requirements

### Requirement: NFR-PERF-002 Vision processing per frame (track mode, cascade)
Vision processing per frame in track mode with the cascade, including the MJPEG luma decode, SHALL take p50 ≤ 1.5 ms and p95 ≤ 2.5 ms on the reference laptop. `cargo xtask bench` SHALL check each `08` §9 stage against its budget scaled by the calibration factor, with a margin of 15 % on the p50 budget and no margin on the p95 budget.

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
