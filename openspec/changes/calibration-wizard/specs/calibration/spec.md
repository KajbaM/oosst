## MODIFIED Requirements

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

### Requirement: FR-CAL-007 A calibration wizard chaining all steps, each also runnable individually
The system SHALL satisfy this requirement: A calibration wizard chaining all steps, each also runnable individually.

Priority: M (Must) · Milestone: M6 · Ref: 13 §7.5 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Wizard chains the steps
- **WHEN** the user starts the calibration wizard
- **THEN** the wizard runs orientation, image quality, scale lock, roll, tap test and zeroing in that order, and each step can also run alone
