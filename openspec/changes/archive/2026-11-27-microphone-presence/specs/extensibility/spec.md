## MODIFIED Requirements

### Requirement: FR-EXT-002 Source-adapter interface used by all inputs (camera, audio, simulator)
The station SHALL list each input (camera, audio and simulator) through one source-adapter interface that gives the devices, the status, the controls and the stream descriptors, and `GET /api/v1/devices/sources` SHALL use only this interface.

Priority: M (Must) · Milestone: M4 · Ref: 18 §2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station lists the simulator source through the adapter interface
- **THEN** the listing has the simulated camera and microphone with the transport `simulator`, a connected status without errors, the camera and audio controls with their unit, range and schema default, and the streams `aim.v1` at the camera mode rate and `audio.env.v1` at 500 Hz

#### Scenario: One source adapter interface
- **WHEN** the station lists inputs
- **THEN** the camera, audio and simulator sources each answer discover, status, controls and stream descriptors through the same adapter interface

#### Scenario: Microphone presence without capture
- **WHEN** no capture runs and the presence check runs with the simulated microphone, then during a microphone disconnect window (`crates/oosst-station/src/audio_tests.rs`)
- **THEN** the audio device link has the microphone present, then not present, and the device id of the selected microphone
