## MODIFIED Requirements

### Requirement: FR-SHOT-006 Decision timing within NFR-LAT-004
The station SHALL decide a candidate when an aim sample with `t ≥ t_shot` arrives (with G7 on: `t ≥ t_shot + shot.confirm_window_ms`), or at the timeout `t_shot + max(interp_max, confirm_window if G7) + 50 ms`. When the camera already gave such a frame, the timeout SHALL be 500 ms later. The station SHALL send `shot.created` at the decision and `shot.updated` after the post-shot window.

Priority: M (Must) · Milestone: M4 · Ref: 09 §5.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a candidate has `t_shot` 1 000 000 µs with `interp_max` 25 ms and a confirmation window of 60 ms
- **THEN** without G7 an aim sample at 1 004 000 µs decides at once and the timeout is 1 075 000 µs, and with G7 the decision needs an aim sample at 1 060 000 µs or the timeout at 1 110 000 µs

#### Scenario: Timeout without the bracketing frame
- **WHEN** the camera frames stop 10 ms before the shot at 30 fps
- **THEN** the decider does not decide at the first poll, and after 150 ms it accepts the shot with `timing` `timeout` and `pos_approx` true

#### Scenario: Bracketing frame present
- **WHEN** a camera frame after the shot is present
- **THEN** the decider decides at once with `timing` `aim_sample` and `pos_approx` false

#### Scenario: Created and updated
- **WHEN** the simulator session records a shot
- **THEN** `shot.created` has the shot time and `followthrough_complete` false, and `shot.updated` comes after the post-shot window with `followthrough_complete` true and `followthrough_mm`

#### Scenario: No camera session
- **WHEN** a candidate arrives and no camera session runs
- **THEN** the decision is immediate with reason `no_session`

#### Scenario: The decision waits for the frame after the shot time
- **WHEN** a sound comes at a frame time, the A/V offset is +14 ms, the camera gives 100 fps and the trace moves with at most 25 mm/s (AT-SHOT-11, `crates/oosst-station/src/shot_decision.rs`)
- **THEN** the frame 10 ms after the sound does not decide, the frame 20 ms after the sound decides with `timing` `aim_sample` and `pos_approx` false, and the position error is at most 0.05 mm

#### Scenario: Late sample of a slow pipeline
- **WHEN** 250 ms after the shot the camera gave frames after the shot, but the newest aim sample is 20 ms before the shot (`crates/oosst-station/src/shot_decision.rs`)
- **THEN** the decider waits, and the first aim sample after the shot decides with `timing` `aim_sample` and `pos_approx` false; without a sample the timeout is 500 ms later
