## MODIFIED Requirements

### Requirement: FR-SIM-001 Scenario-driven simulator
The simulator SHALL take a scenario file (`--simulate <scenario.json>`) and SHALL give the aim trajectory, the camera frames, the microphone audio, the shots and the fault events as deterministic functions of the scenario and the scenario time. With `camera.frame_loop` n, the simulated camera SHALL render each frame of its frame loop once and deliver the kept frames again, so a load test measures the station and not the simulator.

Priority: M (Must) · Milestone: M4 · Ref: 19 §4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the simulator builds the trajectory of the bundled scenario `basic_ap10.json` two times
- **THEN** both trajectories give the same aim point at each scenario time, each shot cycle has an off-target, approach, hold and 1.5 s follow-through part in this order, and the aim point moves less than 2 mm in each 1 ms step

#### Scenario: Invalid scenario files are refused
- **WHEN** a scenario file has an unknown field, an unknown event type, a rotation that is not a quarter turn, or an exposure longer than the frame interval
- **THEN** the simulator refuses the file with an error, and an unknown field is named in the error

#### Scenario: Microphone onsets match the true shot time
- **WHEN** the simulated microphone plays the own shots of a dry-fire or an air scenario into the onset detector with the default audio settings
- **THEN** the detector finds one candidate for each shot and none from the noise, and each onset is within 100 µs of the true onset

#### Scenario: Fault windows and clock jumps
- **WHEN** a scenario has a `camera_disconnect`, `audio_dropout`, `microphone_disconnect` or `clock_jump` event
- **THEN** the matching device is in fault from `t_s` until `t_s` plus `duration_s`, the other devices are not, and a clock jump adds `jump_ms` to the clock from `t_s`

#### Scenario: Simulator supports rotation
- **WHEN** a scenario sets orientation rotate to 90, 180 or 270
- **THEN** the simulator renders rotated frames and does not refuse the scenario

#### Scenario: Simulator draws ring numbers
- **WHEN** the simulator renders a target that has ring numbers
- **THEN** the frames show the ring numbers as the target definition specifies

#### Scenario: Frame loop for load tests
- **WHEN** a scenario sets `camera.frame_loop` to n frames and the simulated camera delivers the frames of two shots (`crates/oosst-core/src/simulator/scenario_tests.rs`, `crates/oosst-station/src/sim/camera.rs`)
- **THEN** in the hold and the follow-through of each shot the camera delivers the n frames from the hold start of the first shot in a loop, in the other phases it delivers frame 0 without the target, it renders each of these frames once, and a value above 1000 is refused with the field name

#### Scenario: Single wrong frame
- **WHEN** a scenario has a `camera.spikes` entry with the error (−12, 5) mm (`crates/oosst-core/src/simulator/render_tests.rs`)
- **THEN** the target in the frame nearest to its time is at the place of the wrong aim, the two frames before and after it do not change, and a time outside the scenario is refused
