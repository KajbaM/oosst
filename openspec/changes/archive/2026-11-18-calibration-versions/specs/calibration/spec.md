## MODIFIED Requirements

### Requirement: FR-CAL-001 Implement the complete detection → aim-point transform exactly as…
The system SHALL satisfy this requirement: Implement the complete detection → aim-point transform exactly as specified, once, in the core.

Priority: M (Must) · Milestone: M1 · Ref: 10 §4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Station uses the complete transform
- **WHEN** the simulator places the target +10 px in u with s = 2 px/mm, mirror_h true, roll 0 and zero 0
- **THEN** the station aim point is (+5.0, 0.0) mm (AT-CAL-02)

#### Scenario: Roll is applied
- **WHEN** the calibration has roll 10 degrees and a_cam is (10, 0) mm
- **THEN** the station aim point is (9.848, -1.736) mm within 0.001 mm (AT-CAL-04)

### Requirement: FR-CAL-015 Calibration profiles per equipment × range setup, with immutable…
The system SHALL satisfy this requirement: Calibration profiles per equipment × range setup, with immutable versions and history.

Priority: M (Must) · Milestone: M6 · Ref: 10 §8–9 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Every calibration change creates a version
- **WHEN** orientation, scale, roll, zero, lens or reference pixel changes
- **THEN** the station stores a new immutable calibration version with a timestamp, a reason and its parent, and the earlier versions stay readable

#### Scenario: Aim samples are attributable to a version
- **WHEN** a calibration version changes during a session
- **THEN** the session stream records a version-change event, and each aim sample resolves to exactly one calibration version

#### Scenario: Profile per equipment and range setup
- **WHEN** a session starts with an equipment profile and a target
- **THEN** the station loads the calibration profile for that equipment and target, and creates an empty one if none exists

### Requirement: FR-CAL-011 Last-shot correction by clicking the true or desired position
The system SHALL satisfy this requirement: Last-shot correction by clicking the true or desired position.

Priority: M (Must) · Milestone: M5 · Ref: 10 §6.6 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Correct an ended session from History
- **WHEN** the user corrects a shot of an ended session in History with scope whole session
- **THEN** a new calibration version is stored, every shot of the session moves by the same delta, scores are recomputed and an audit entry is written

### Requirement: FR-CAL-012 Manual nudge (configurable step) and numeric zero entry
The system SHALL satisfy this requirement: Manual nudge (configurable step) and numeric zero entry.

Priority: M (Must) · Milestone: M5 · Ref: 10 §6.6 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Nudge creates a version
- **WHEN** the user nudges the zero by one step to the right
- **THEN** zero x increases by calibration.nudge_step_mm and a calibration version with reason nudge is stored

### Requirement: FR-CAL-014 Retroactive application scope
The system SHALL satisfy this requirement: Retroactive application scope: from now, current series, whole session. Recompute and audit.

Priority: M (Must) · Milestone: M6 · Ref: 10 §6.7 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Current-series scope recomputes from raw detections
- **WHEN** the scale or roll changes with scope current series
- **THEN** every shot and trace sample of the current series is recomputed from the stored raw detections, earlier series stay unchanged and an audit entry is written (AT-CAL-07)

#### Scenario: Restore a previous version
- **WHEN** the user applies the previous calibration version with scope whole session
- **THEN** positions and scores are equal to the values before the change
