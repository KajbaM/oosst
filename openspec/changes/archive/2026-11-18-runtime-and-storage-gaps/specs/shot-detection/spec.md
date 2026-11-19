## MODIFIED Requirements

### Requirement: FR-SHOT-008 Shot position by interpolation of raw detections at the shot time
The system SHALL satisfy this requirement: Shot position by interpolation of raw detections at the shot time. `pos_approx` and `unscored` handling.

Priority: M (Must) · Milestone: M4 · Ref: 09 §7 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Interpolation record is persisted
- **WHEN** the station stores a shot
- **THEN** the shot row stores the bracketing frame seqs, the interpolation weight, pos_approx and timing_approx
