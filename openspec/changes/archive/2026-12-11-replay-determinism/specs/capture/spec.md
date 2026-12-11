## MODIFIED Requirements

### Requirement: FR-CAP-011 Simulator camera and microphone devices driven by scenario files
With `--simulate <scenario.json>` the station SHALL replace the cameras and the microphones with one simulated camera `oosst-sim-camera` and one simulated microphone `oosst-sim-microphone`, driven by the scenario file. Real devices SHALL be hidden. The simulated devices SHALL feed the real pipeline, SHALL take mode and control changes, and SHALL accept injected faults.

Priority: M (Must) · Milestone: M4 · Ref: 19 §4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station runs `testdata/scenarios/accuracy_ap10.json` with a camera session (`crates/oosst-station/tests/simulator_pipeline.rs`)
- **THEN** `devices` is "simulated", the one camera and the first audio input are the simulated devices, the microphone runs, each planned shot gives one shot with a time error ≤ 500 µs, a position error ≤ 0.05 mm and the true score (±1 tenth only near a 0.1 boundary), and a 1.5 s camera disconnect stops and restarts the camera while the session runs

#### Scenario: Scenario file option
- **WHEN** the station starts with `--simulate testdata/scenarios/basic_ap10.json` or `--simulate=testdata/scenarios/basic_ap10.json` (`crates/oosst-station/src/cli.rs`)
- **THEN** both select the scenario file, and `--simulate` without a file is refused

#### Scenario: Simulated camera
- **WHEN** the station uses `testdata/scenarios/basic_ap10.json` (`crates/oosst-station/src/sim/mod.rs`, `crates/oosst-station/src/sim/camera.rs`)
- **THEN** the mode is MJPG 640×480 at 100 fps, the calibration is 1.7 px/mm, only `oosst-sim-camera` is listed and `video0` is refused, the camera has 3 modes (the second at 50 fps) and 10 controls, 30 fps is refused, the preview is a 640×480 JPEG, and frame 3 is at 30 000 µs

#### Scenario: Rendered frames show the true aim
- **WHEN** the core renders the accuracy scenario at −400 ms, −10 ms, 0 and +7 ms of each shot (`crates/oosst-core/src/simulator/scenario_tests.rs`)
- **THEN** the same seed gives the same frame, the detected radius is within 0.5 px, the aim point is within 0.05 mm of the truth, and a frame with the target away gives no detection

#### Scenario: Render-ahead keeps the scenario rate
- **WHEN** one render of a simulated frame takes longer than the frame period, and the sensor asks for the frames of the next indices (`crates/oosst-station/src/sim/render_ahead.rs`)
- **THEN** more than one worker thread renders the frames ahead of their time, each frame has the same bytes as a direct render of its index, and a new script origin or a new rate step gives frames of the new trajectory and step only
