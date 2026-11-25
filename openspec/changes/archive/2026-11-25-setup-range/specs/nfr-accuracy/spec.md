## MODIFIED Requirements

### Requirement: NFR-ACC-003 The system works over the setup range of 60–250 px black-circle…
Detection SHALL meet the accuracy of `08` §10 row 1 over the setup range of 60–250 px black-disk diameter. The scale lock of the camera page and of the calibration wizard SHALL report the diameter and SHALL warn outside the range.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the default cascade detects 20 seeded synthetic disks of r = 30 px and of r = 125 px (`crates/oosst-core/src/vision/accuracy_tests.rs`)
- **THEN** the centre RMS error is at most 0.03 px at both ends of the range

#### Scenario: Warning outside the range
- **WHEN** the camera scale lock finds a disk of 40 px or 260 px, or the wizard scale lock has a median radius of 29 px or 126 px (`crates/oosst-station/src/camera/platform.rs`, `crates/oosst-core/src/wizard/scale.rs`)
- **THEN** the camera page warns "Detected black disk is 40 px; 60-250 px is recommended", and the wizard result has `in_range` false; 60 px, 100 px and 250 px are in range

#### Scenario: Wizard range check
- **WHEN** the wizard scale lock runs with a 119 px disk (`web/e2e/wizard.spec.ts`)
- **THEN** the step lists "Black disk 119 px wide (setup range 60–250 px)" as Pass
