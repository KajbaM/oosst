## MODIFIED Requirements

### Requirement: FR-SHOT-008 Shot position by interpolation of raw detections at the shot time
The station SHALL interpolate the shot position at `t_shot` linearly between the bracketing valid raw detections (u, v) when they are at most `gap_break` apart, and SHALL then transform it. With a gap or one side only, it SHALL use the nearest valid sample within `interp_max` with `pos_approx`. With no valid sample within `interp_max`, the core result SHALL be `Unscored`.

Priority: M (Must) · Milestone: M4 · Ref: 09 §7 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** valid samples are at (0, 0) at 100 ms and (1, 2) at 110 ms, with `gap_break` 40 ms and `interp_max` 25 ms
- **THEN** a shot at 105 ms is at (0.5, 1.0) with weight 0.5, and a shot at 107.5 ms is at (0.75, 1.5) with weight 0.75 and the bracketing seqs 0 and 1

#### Scenario: Gap and no sample
- **WHEN** valid samples are at 100 ms and 200 ms
- **THEN** a shot at 120 ms is `Approx` at the sample of 100 ms (`pos_approx`), and a shot at 150 ms is `Unscored`

#### Scenario: Properties
- **WHEN** a shot time is equal to a sample time, or is between two samples within `gap_break`
- **THEN** the position is that sample with weight 0, or a point on the segment between the samples with a weight in [0, 1]

#### Scenario: Camera history
- **WHEN** the station finds the aim of a trigger 305 ms after the first of 41 frames at 10 ms intervals
- **THEN** it interpolates between the frames 30 and 31 with weight 0.5 and `pos_approx` false, isolated rejected frames do not change the result, and a target lost 145 ms before the trigger gives "not visible"

#### Scenario: No position
- **WHEN** G4 is off and the target is not visible at the shot time
- **THEN** the station rejects the candidate with `not_aiming`, because the session cannot store `unscored` shots yet (`21` Q-SHOT-6)

#### Scenario: Interpolation record is persisted
- **WHEN** the station stores a shot
- **THEN** the shot row stores the bracketing frame seqs, the interpolation weight, pos_approx and timing_approx

#### Scenario: Onset and A/V offset of the decision
- **WHEN** two shots use the A/V offsets 14 000 µs and 9 000 µs, and later the shot delay changes or the session state no longer has the sound event
- **THEN** each shot row has the offset of its own decision and its onset, and `t_shot_us` is the new shot time
