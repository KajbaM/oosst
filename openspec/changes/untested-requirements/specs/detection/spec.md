## MODIFIED Requirements

### Requirement: FR-DET-002 D2 radial edge circle fit
D2 SHALL cast `d2.rays` rays from an initial estimate, take the strongest dark-to-light edge on each ray, reject weak, out-of-frame and ambiguous rays, and fit a circle with RANSAC, a Taubin fit and Gauss-Newton steps. With a locked scale it SHALL fit only the centre. A partial disc with a free radius SHALL not give a valid result.

Priority: M (Must) · Milestone: M2 · Ref: 08 §4.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** D2 refines 24 seeded base discs (r 50 px, blur σ 1 px, noise σ 4 levels) in 160×160 frames from an estimate up to 3 px off with a radius up to 2 px off (`crates/oosst-core/src/vision/d2_tests.rs`)
- **THEN** the centre RMS is at most 0.03 px with a free and with a locked radius, 2 px ring lines and pellet holes give a bias and an RMS of at most 0.05 px, MJPEG quality 70 gives an RMS of at most 0.1 px, and a 40-level gradient gives a bias of at most 0.1 px

#### Scenario: Partial disk
- **WHEN** 40 % of the disc is outside the frame (`crates/oosst-core/src/vision/d2_tests.rs`)
- **THEN** with a locked radius the maximum error is at most 0.2 px, also from an estimate 0.25R into the frame with radius 0.8R, the fit is valid with a fixed radius, `border_touch` and out-of-frame rays, and with a free radius the fit is not valid and D2 gives no candidate

#### Scenario: Rays, quality and inputs
- **WHEN** D2 runs on a full disc, a blank frame and without an estimate (`crates/oosst-core/src/vision/d2_tests.rs`)
- **THEN** it casts 90 rays, finds at least 85 inliers, a coverage above 0.99, a residual below 0.2 px, a contrast of 175 ± 15 and a radius within 0.1 px, the confidence is the inlier fraction × (1 − residual/1.5), a blank frame gives no valid fit with each ray weak, out of frame or ambiguous, and a prediction gives a result only together with r_expected

#### Scenario: Outliers and determinism
- **WHEN** D2 meets an extra dark disc on the edge band, a 0.15R pellet hole near the edge, a track ROI that cuts the disc, and the same input two times (`crates/oosst-core/src/vision/d2_tests.rs`)
- **THEN** the extra disc gives an RMS of at most 0.05 px, the large hole gives a bias of at most 0.05 px, the cut ROI gives `border_touch` and an error below 0.2 px, and the two results are equal

#### Scenario: Coverage limit with a held and a free radius
- **WHEN** D2 refines a noise-free disc with fewer than 36 rays, so that each ray covers its own 10° of the circle (`crates/oosst-core/src/vision/d2_tests.rs`)
- **THEN** with a held radius 12 rays (coverage 0.33) give no valid fit and 13 rays (0.36) give a valid fit, with a free radius 21 rays (0.58) give no valid fit and 22 rays (0.61) give a valid fit, and `detect` gives a candidate only for a valid fit

### Requirement: FR-DET-013 All detection parameters adjustable live, with immediate effect
Each detection parameter of `08` §11 SHALL have a Settings control that takes its range and default from the settings schema. The station SHALL use a changed value from the next frame without a restart and SHALL keep the tracking state. The detection counters SHALL restart only when the detection settings change.

Priority: M (Must) · Milestone: M6 · Ref: 08 §11 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station builds its detector from changed settings (`crates/oosst-station/src/camera/platform.rs`)
- **THEN** `d2.rays` 24 gives 12 to 24 D2 edge points instead of more than 24, `d3.min_contrast` 255 makes the D3 probe find nothing, a fixed D1 threshold of 20 makes the D1 probe find nothing, and a change of `trace.gap_break_ms` only does not restart the detection counters

#### Scenario: Each parameter has a control
- **WHEN** the settings coverage and parameter tests read the schema (`web/src/settingsCoverage.test.ts`, `web/src/detectorParameters.test.ts`)
- **THEN** each schema key has a control or a listed exemption, there is one field for each `d2.*` and `d3.*` key, and the fields take the kind, range and default from the schema (for example `d2.rays` 24 to 360, default 90)

#### Scenario: Parameters are applied from the Settings page
- **WHEN** the user changes D2 and D3 parameters, the tracking tolerances and the fixed dark threshold in Settings (`web/e2e/live.spec.ts`)
- **THEN** an out-of-range rays value 400 is not sent, "Apply parameters" shows "Applied. The station uses these values from the next frame." and the station holds rays 120, `fixed_radius` on and `min_contrast` 40, the radius tolerance 15 and the gap break 150 ms are stored, the threshold 999 is clamped to 255, and each reset restores the defaults

#### Scenario: A changed gate keeps the tracking state
- **WHEN** the tracker gets a `gate.min_confidence` of 0.7 after 10 valid samples with the confidence 0.6, and then the default again (`crates/oosst-core/src/vision/tracker_tests.rs`)
- **THEN** the state and the counters do not change with the settings, the next sample has the flag `REJ_CONFIDENCE`, the first sample after the default is valid, and the episode stays open without a second start
