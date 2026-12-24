## MODIFIED Requirements

### Requirement: FR-EXT-001 Stream-kind registry with the reserved kinds
The core SHALL have one stream-kind registry with the kinds `aim.v1`, `audio.env.v1`, `sys.perf.v1`, `hr.bpm.v1`, `hr.rr.v1`, `imu.v1`, `resp.v1`, `trigger.force.v1`, `ecg.v1` and `resp.rate.v1`, each with its record layout and an encoder and a decoder. No kind of this list SHALL be reserved.

Priority: M (Must) · Milestone: M11 · Ref: 18 §1 · Origin: `docs/archive/04-functional-requirements.md`; `sensor-streams`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the registry test lists `StreamKind::ALL`
- **THEN** the list has the ten kinds in registry order, `from_id` gives each kind back from its id, no kind is marked reserved, and the id `gps.v1` is refused with `unknown stream kind "gps.v1"`

#### Scenario: Reserved kinds encode and decode
- **WHEN** the core encodes one record of each sensor kind
- **THEN** the chunk bytes equal the golden bytes of the stream tests, and the decode gives back the same records

#### Scenario: Respiration rate record
- **WHEN** the core encodes a `resp.rate.v1` record 250 000 µs after the chunk start with the rate 14.5 breaths/min and the flags 1
- **THEN** the record has 12 bytes: `dt_us` 250000 as u32, the rate 14.5 as f32, the flags 1 as u16 and a zero u16

### Requirement: FR-EXT-002 Source-adapter interface used by all inputs (camera, audio, simulator)
The station SHALL list each input (camera, audio, sensor and simulator) through one source-adapter interface that gives the devices, the status, the controls and the stream descriptors, and `GET /api/v1/devices/sources` SHALL use only this interface.

Priority: M (Must) · Milestone: M4 · Ref: 18 §2 · Origin: `docs/archive/04-functional-requirements.md`; sensors: `sensor-streams`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station lists the simulator source through the adapter interface
- **THEN** the listing has the simulated camera and microphone with the transport `simulator`, a connected status without errors, the camera and audio controls with their unit, range and schema default, and the streams `aim.v1` at the camera mode rate and `audio.env.v1` at 500 Hz

#### Scenario: One source adapter interface
- **WHEN** the station lists inputs
- **THEN** the camera, audio, sensor and simulator sources each answer discover, status, controls and stream descriptors through the same adapter interface

#### Scenario: Microphone presence without capture
- **WHEN** no capture runs and the presence check runs with the simulated microphone, then during a microphone disconnect window (`crates/oosst-station/src/audio_tests.rs`)
- **THEN** the audio device link has the microphone present, then not present, and the device id of the selected microphone

#### Scenario: Simulated sensor in the list
- **WHEN** the scenario has a simulated IMU at 1000 Hz, `sensors.enabled` is true and a client reads `GET /api/v1/devices/sources`
- **THEN** the list has a source with the stream `imu.v1` at 1000 Hz and the transport `simulator`
