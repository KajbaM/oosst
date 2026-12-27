## ADDED Requirements

### Requirement: FR-SHOT-016 Optional recoil correction of the shot position
With `trace.recoil_correction` on (default off), a live shot SHALL take its position from the path of the samples before the shot when the next valid sample is more than 6 × the usual distance of the last 400 ms from this path, and more than 1 nominal mm. A dry shot, or fewer than 8 usual distances, SHALL use FR-SHOT-008 without change.

Priority: S (Should) · Milestone: M4 · Ref: 09 §7

#### Scenario: The correction is off
- **WHEN** the setting has its default value, a shot is 5 ms after the last frame, and the next frame is 60 mm higher
- **THEN** the position is the linear interpolation between the two frames with the weight 0.5

#### Scenario: Muzzle flip in the next frame
- **WHEN** the setting is on, the aim moves 0.1 mm for each frame of 10 ms, a shot is 5 ms after the last frame, and the next frame is 60 mm higher
- **THEN** the position is on the path of the frames before the shot, and the record has these frames with the weight 1.25

#### Scenario: Dry shot
- **WHEN** the setting is on and the station labels the shot dry
- **THEN** the position is the linear interpolation, also with a sudden movement in the next frame

#### Scenario: Normal motion
- **WHEN** the setting is on and the next frame is less than 1 mm from the path
- **THEN** the position is the linear interpolation between the two frames with the weight 0.5

#### Scenario: Restless hold
- **WHEN** the setting is on, the aim moves some millimetres between the frames of the hold, and the next frame is 8 mm from the path
- **THEN** the position is the linear interpolation

#### Scenario: Simulated recoil
- **WHEN** the simulator gives 200 shots with a muzzle flip at 60, 100 and 200 fps
- **THEN** the median position error with the correction is at most 0.3, 0.15 and 0.1 mm, and the same shots without the flip keep the interpolated position

#### Scenario: Change of the shot delay
- **WHEN** the user changes the shot delay of a stored session with the setting on, and the first frame after the new time of a live shot shows the recoil
- **THEN** the new position is on the path of the frames before the new shot time

#### Scenario: Series through the devices
- **WHEN** the setting is on and five live shots 0.7 s apart have a flip of 40 mm each
- **THEN** the session has five shots, each within 0.5 ms and 1 mm of the ground truth, and the median position error is at most 0.2 mm

## MODIFIED Requirements

### Requirement: FR-SHOT-008 Shot position by interpolation of raw detections at the shot time
The station SHALL interpolate the shot position at `t_shot` linearly between the bracketing valid raw detections (u, v) when they are at most `gap_break` apart, and SHALL then transform it. With a gap or one side only, it SHALL use the nearest valid sample within `interp_max` with `pos_approx`. With no valid sample within `interp_max`, the core result SHALL be `Unscored`. FR-SHOT-016 gives an optional exception for recoil.

Priority: M (Must) · Milestone: M4 · Ref: 09 §7 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** valid samples are at (0, 0) at 100 ms and (1, 2) at 110 ms, with `gap_break` 40 ms and `interp_max` 25 ms
- **THEN** a shot at 105 ms is at (0.5, 1.0) with weight 0.5, and a shot at 107.5 ms is at (0.75, 1.5) with weight 0.75 and the bracketing seqs 0 and 1

#### Scenario: Gap and no sample
- **WHEN** valid samples are at 100 ms and 200 ms
- **THEN** a shot at 120 ms is `Approx` at the sample of 100 ms (`pos_approx`), and a shot at 150 ms is `Unscored`

#### Scenario: Properties
- **WHEN** a shot time is equal to a sample time, or is between two samples within `gap_break` without the recoil correction (FR-SHOT-016)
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
