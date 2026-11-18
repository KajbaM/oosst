# Calibration Specification

## Purpose
Requirements for calibration. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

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

### Requirement: FR-CAL-002 Orientation settings, and a wizard that auto-detects sign errors
The system SHALL satisfy this requirement: Orientation settings, and a wizard that auto-detects sign errors.

Priority: M (Must) · Milestone: M6 · Ref: 10 §3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Wizard detects a mirrored axis
- **WHEN** the simulated camera is mirrored horizontally and the user moves the muzzle to the right
- **THEN** the wizard detects that the aim point moves in -x and proposes mirror_h

#### Scenario: Wizard detects a rotation
- **WHEN** the simulated camera is rotated 90 degrees and the user moves the muzzle right, then up
- **THEN** the wizard proposes rotate 90 and the next check passes with +x then +y

### Requirement: FR-CAL-003 Image-quality assistant
The system SHALL satisfy this requirement: Image-quality assistant: sharpness, contrast, blur estimate, fps check.

Priority: S (Should) · Milestone: M6 · Ref: 10 §6.2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-CAL-004 Scale modes locked/auto/manual
The system SHALL satisfy this requirement: Scale modes locked/auto/manual. Scale-lock wizard step with a stability report.

Priority: M (Must) · Milestone: M6 · Ref: 10 §4.2, §6.3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Scale lock collects enough samples
- **WHEN** the user runs the scale-lock step
- **THEN** the station collects at least 100 valid detections over at least 1 s and sets s_locked = median(r) / R_ref

#### Scenario: Unstable detection warning
- **WHEN** the IQR of r divided by the median is above 2 %
- **THEN** the report shows the spread and warns about unstable detection with advice on lighting or focus

### Requirement: FR-CAL-005 Roll wizard (PCA of a horizontal sweep, vertical verification)
The system SHALL satisfy this requirement: Roll wizard (PCA of a horizontal sweep, vertical verification).

Priority: S (Should) · Milestone: M6 · Ref: 10 §6.4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Roll from a horizontal sweep
- **WHEN** the simulator sweeps horizontally at 7 degrees roll for 3 to 5 s
- **THEN** the wizard sets roll to 7 degrees within 0.5 degrees (AT-CAL-08)

#### Scenario: Vertical verification
- **WHEN** the vertical sweep principal axis is outside 90 plus or minus 5 degrees
- **THEN** the wizard rejects the result and asks the user to repeat

### Requirement: FR-CAL-006 A/V tap-test wizard (median/MAD, acceptance criteria)
The system SHALL satisfy this requirement: A/V tap-test wizard (median/MAD, acceptance criteria).

Priority: M (Must) · Milestone: M6 · Ref: 09 §6.2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Tap test accepts a consistent offset
- **WHEN** the simulator generates 6 taps with a 12 ms video delay and 1 ms jitter
- **THEN** the wizard measures the video onset per tap, stores av_offset_us within 1 ms of 12 ms and reports the MAD

#### Scenario: Tap test rejects inconsistent taps
- **WHEN** fewer than 5 taps are found or the MAD is above 3 ms
- **THEN** the wizard does not store the offset and asks the user to repeat

### Requirement: FR-CAL-007 A calibration wizard chaining all steps, each also runnable individually
The system SHALL satisfy this requirement: A calibration wizard chaining all steps, each also runnable individually.

Priority: M (Must) · Milestone: M6 · Ref: 13 §7.5 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Wizard chains the steps
- **WHEN** the user starts the calibration wizard
- **THEN** the wizard runs orientation, image quality, scale lock, roll, tap test and zeroing in that order, and each step can also run alone

### Requirement: FR-CAL-010 MPI zeroing with N calibration shots (excluded from results)
The system SHALL satisfy this requirement: MPI zeroing with N calibration shots (excluded from results).

Priority: M (Must) · Milestone: M6 · Ref: 10 §6.6 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: MPI zero from calibration shots
- **WHEN** the user fires 3 calibration shots at (1,1), (3,1) and (2,4) mm while aiming at the centre
- **THEN** the zero changes by (-2, -2) mm (AT-CAL-06), a calibration version with reason mpi is stored and the shots have kind calibration

#### Scenario: Calibration shots are excluded
- **WHEN** a session contains calibration shots
- **THEN** the shots do not count in totals, series, statistics or metrics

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

### Requirement: FR-CAL-016 Warn when calibration is old (> 14 days), the target changed, or the…
The system SHALL satisfy this requirement: Warn when calibration is old (> 14 days), the target changed, or the scale is not locked.

Priority: S (Should) · Milestone: M6 · Ref: 13 §3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above
