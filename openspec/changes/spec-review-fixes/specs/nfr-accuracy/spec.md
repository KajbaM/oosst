## MODIFIED Requirements

### Requirement: NFR-ACC-002 Detection accuracy of docs/08 §10
The default detection cascade SHALL meet each accuracy row of `08` §10 on synthetic 640×480 frames, for example a centre RMS error ≤ 0.03 px for a full disc of r = 50 px.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core accuracy tests render 20 seeded sub-pixel centres of a full disc with r = 50 px, blur σ = 1 px and noise σ = 4 levels
- **THEN** the centre RMS error is at most 0.03 px for the cascade D1 + D2 and at most 0.08 px for D1 only

#### Scenario: Other rows of 08 §10
- **WHEN** the same tests render white ring lines in the disc, 40 % of the disc outside the frame with a locked radius, MJPEG quality 70, a linear gradient of 40 levels, and a pellet hole of r = 0.04R
- **THEN** the bias is at most 0.05 px, the maximum error is at most 0.2 px, the RMS error is at most 0.1 px, the bias is at most 0.1 px with Otsu and adaptive thresholds, and the bias is at most 0.05 px

#### Scenario: One-frame impostor
- **WHEN** the tracker gets 20 frames and one frame has an impostor blob 30 px away
- **THEN** the impostor sample is not valid and has the `SPIKE` or `REJECTED` flag, and the other 19 samples are valid with an error below 0.1 px

### Requirement: NFR-ACC-003 Accuracy over the 60–250 px setup range
Detection SHALL meet the accuracy of `08` §10 row 1 over the setup range of 60–250 px black-disc diameter. The scale lock of the camera page and of the calibration wizard SHALL report the diameter and SHALL warn outside the range.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the default cascade detects 20 seeded synthetic discs of r = 30 px and of r = 125 px (`crates/oosst-core/src/vision/accuracy_tests.rs`)
- **THEN** the centre RMS error is at most 0.03 px at both ends of the range

#### Scenario: Warning outside the range
- **WHEN** the camera scale lock finds a disc of 40 px or 260 px, or the wizard scale lock has a median radius of 29 px or 126 px (`crates/oosst-station/src/camera/platform.rs`, `crates/oosst-core/src/wizard/scale.rs`)
- **THEN** the camera page warns "Detected black disc is 40 px; 60-250 px is recommended", and the wizard result has `in_range` false; 60 px, 100 px and 250 px are in range

#### Scenario: Wizard range check
- **WHEN** the wizard scale lock runs with a 119 px disc (`web/e2e/wizard.spec.ts`)
- **THEN** the step lists "Black disc 119 px wide (setup range 60–250 px)" as Pass
