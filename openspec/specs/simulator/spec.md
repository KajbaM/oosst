# Simulator Specification

## Purpose
The simulator for development and tests: scenario files, the ground truth of a scenario and the simulator controls in the UI. Narrative: `docs/design/19-testing-and-quality.md` §4.

## Requirements

### Requirement: FR-SIM-001 Scenario-driven simulator
The simulator SHALL take a scenario file (`--simulate <scenario.json>`) and SHALL give the aim trajectory, the camera frames, the microphone audio, the shots and the fault events as deterministic functions of the scenario and the scenario time. With `camera.frame_loop` n, the simulated camera SHALL render each frame of its loop once and deliver the kept frames again.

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

#### Scenario: The frames keep their bytes
- **WHEN** the simulator renders frames of a scenario with ring lines, ring numbers, holes, motion blur, a flickering light or a quarter turn (`crates/oosst-core/src/simulator/render_tests.rs`, `crates/oosst-core/src/simulator/disk.rs`)
- **THEN** each frame has the same bytes as the frame of version 0.10.0, so the golden datasets and the accuracy limits keep their meaning

### Requirement: FR-SIM-002 Ground-truth export for tests
The station SHALL give the ground truth of the running scenario as an `oosst.sim.truth.v1` document at `GET /api/v1/simulator/truth`, with the planned shots, the sounds, the events, the A/V offset, the session origin and, on request, the sampled aim path.

Priority: M (Must) · Milestone: M4 · Ref: 19 §4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a test reads `GET /api/v1/simulator/truth` of the `basic_ap10.json` scenario
- **THEN** the document has `schema` `oosst.sim.truth.v1`, one entry in `shots` for each planned shot with `number`, `t_us`, `onset_us`, `x_mm`, `y_mm` and `score_tenths`, one entry in `sounds` for each own shot, neighbour shot and handling noise, the scenario `events`, `av_offset_us` and `session_origin_us`

#### Scenario: Sampled path on request
- **WHEN** the request has `step_ms` of 1 or more
- **THEN** the document also has `path` with one aim sample for each step from `from_ms` to `to_ms`, and a `step_ms` below 1 gives 400

#### Scenario: Times out of range
- **WHEN** a request has a `from_ms`, a `to_ms` or a `step_ms` that is not in the 32-bit range (about 24 days) (`crates/oosst-station/tests/simulator_pipeline.rs`)
- **THEN** the station answers 400 `invalid_args`, and the connection stays open

#### Scenario: Recorded shots match the ground truth
- **WHEN** a camera session runs on the simulated devices and the test compares each recorded shot with the planned shot of the ground truth
- **THEN** the session has one shot for each planned shot, each shot time is within 0.5 ms, each position is within 0.05 mm and each score is within 0.1 ring of the ground truth

#### Scenario: Random scenes each night
- **WHEN** the Nightly runs camera sessions in random scenes: 5 targets, a black of 20 to 150 px radius, a contrast of 60 to 190 grey levels, noise, blur, 30 to 100 fps, and shooters with and without recoil (`tools/random/kinds/scenes.mjs`, `docs/design/19-testing-and-quality.md` §2.9)
- **THEN** each session has each planned shot and no other shot, without recoil each position error is at most 1 px plus 3 % of the radius of the black, and with recoil (50 fps or more) the limit grows with the hold and the frame period (`docs/design/09-shot-detection-and-av-sync.md` §7)

#### Scenario: No ground truth without simulated devices
- **WHEN** the station runs with native devices and a client reads `GET /api/v1/simulator/truth`
- **THEN** the station answers 404

### Requirement: FR-SIM-003 Simulator controls in the UI
The UI SHALL give the owner of a simulator station controls to fire a simulated shot, inject a neighbour shot or handling noise, and inject a camera disconnect, a microphone disconnect, an audio dropout or a clock jump.

Priority: S (Should) · Milestone: M5 · Ref: 17 §3.7 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the owner presses "Simulate shot" in a running simulator session
- **THEN** the UI sends `sim.shot`, and the station records one shot at the current session time with the simulated aim point at that time

#### Scenario: Fault injection controls
- **WHEN** the station runs in simulator mode
- **THEN** the UI offers camera disconnect, microphone disconnect, audio dropout, clock jump, neighbour shot and handling noise, and each control posts the matching simulator event

#### Scenario: Injected events show their result
- **WHEN** the owner injects each fault and noise control in a camera session on the simulator station
- **THEN** a camera or microphone disconnect shows the "Camera lost" or "Microphone lost" banner until the device reconnects, a clock jump increases the clock resynchronisations, an audio dropout increases the lost samples, and the station rejects each injected neighbour shot and handling noise

#### Scenario: Injected sound does not depend on the injection time
- **WHEN** two stations run the same scenario, and each gets the same sequence of injected `neighbour_shot` and `handling_noise` events at different request times
- **THEN** the n-th injected sound has the same samples in both stations, and only its start time differs

#### Scenario: Scenario sounds do not change
- **WHEN** a scenario file has a `neighbour_shot` or `handling_noise` event
- **THEN** the simulator gives the same samples for that sound as before this change

#### Scenario: No controls outside dev mode
- **WHEN** the station runs with native devices, or the client cannot send the `sim.*` commands
- **THEN** the UI shows no simulator fault or noise controls
