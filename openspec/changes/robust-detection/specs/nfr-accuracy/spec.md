# NFR accuracy: delta of robust-detection

## RENAMED Requirements

- FROM: `### Requirement: NFR-ACC-003 Accuracy over the 60–250 px setup range`
- TO: `### Requirement: NFR-ACC-003 Accuracy from a 60 px black disc`

## MODIFIED Requirements

### Requirement: NFR-ACC-003 Accuracy from a 60 px black disc
Detection SHALL meet the accuracy of `08` §10 row 1 for each black disc with a diameter of at least 60 px that fits in the image. There SHALL be no upper limit. The scale lock of the camera page and of the calibration wizard SHALL report the diameter and SHALL warn below 60 px.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the default cascade detects 20 seeded synthetic discs of r = 30 px and of r = 125 px (`crates/oosst-core/src/vision/accuracy_tests.rs`)
- **THEN** the centre RMS error is at most 0.03 px for both radii

#### Scenario: Warning outside the range
- **WHEN** the camera scale lock finds a disc of 40 px or 339 px, or the wizard scale lock has a median radius of 29 px, 30 px or 169.5 px (`crates/oosst-station/src/camera/platform/tests.rs`, `crates/oosst-core/src/wizard/scale.rs`)
- **THEN** the camera page warns "Detected black disc is 40 px; at least 60 px is recommended" for 40 px and gives no warning for 339 px, and the wizard result has `in_range` false only for 29 px

#### Scenario: Wizard range check
- **WHEN** the wizard scale lock runs with a 119 px disc (`web/e2e/wizard.spec.ts`)
- **THEN** the step lists "Black disc 119 px wide (60 px or more)" as Pass

#### Scenario: Large disc
- **WHEN** the default cascade detects discs of r 169.5 and 210 px at 640×480, r 300 px at 1280×720 and r 450 px at 1920×1080, with and without a locked scale (`crates/oosst-core/src/vision/robustness_tests.rs`)
- **THEN** the centre error is at most 0.05 px and the confidence is at least 0.95
