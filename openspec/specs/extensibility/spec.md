# Extensibility Specification

## Purpose
Extension points for future sensors: the stream-kind registry, the source-adapter interface, the analyzer registry, the reserved protocol channels, the device cards and the generic timeline lane. Narrative: `docs/design/18-extensibility-and-future-sensors.md`.

## Requirements

### Requirement: FR-EXT-001 Stream-kind registry with the reserved kinds
The core SHALL have one stream-kind registry with the v1 kinds `aim.v1`, `audio.env.v1` and `sys.perf.v1` and the reserved kinds `hr.bpm.v1`, `hr.rr.v1`, `imu.v1`, `resp.v1`, `trigger.force.v1` and `ecg.v1`, each with its record layout and an encoder and a decoder.

Priority: M (Must) · Milestone: M1 · Ref: 18 §1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the registry test lists `StreamKind::ALL`
- **THEN** the list has the nine kinds in registry order, `from_id` gives each kind back from its id, the reserved kinds are marked reserved, and the id `gps.v1` is refused with `unknown stream kind "gps.v1"`

#### Scenario: Reserved kinds encode and decode
- **WHEN** the core encodes one record of each reserved kind
- **THEN** the chunk bytes equal the golden bytes of the stream tests, and the decode gives back the same records

### Requirement: FR-EXT-002 Source-adapter interface used by all inputs (camera, audio, simulator)
The station SHALL list each input (camera, audio and simulator) through one source-adapter interface that gives the devices, the status, the controls and the stream descriptors, and `GET /api/v1/devices/sources` SHALL use only this interface.

Priority: M (Must) · Milestone: M4 · Ref: 18 §2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station lists the simulator source through the adapter interface
- **THEN** the listing has the simulated camera and microphone with the transport `simulator`, a connected status without errors, the camera and audio controls with their unit, range and schema default, and the streams `aim.v1` at the camera mode rate and `audio.env.v1` at 500 Hz

#### Scenario: One source adapter interface
- **WHEN** the station lists inputs
- **THEN** the camera, audio and simulator sources each answer discover, status, controls and stream descriptors through the same adapter interface

#### Scenario: Microphone presence without capture
- **WHEN** no capture runs and the presence check runs with the simulated microphone, then during a microphone disconnect window (`crates/oosst-station/src/audio_tests.rs`)
- **THEN** the audio device link has the microphone present, then not present, and the device id of the selected microphone

### Requirement: FR-EXT-003 Analyzer registry
The core SHALL compute each per-shot metric with an analyzer of one analyzer registry, and each registered metric definition SHALL name the analyzer that produces it.

Priority: M (Must) · Milestone: M1 · Ref: 18 §5 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the registry test runs each analyzer of `ANALYZERS` on a shot context
- **THEN** each analyzer id is unique and starts with `core.`, each analyzer needs the `aim.v1` stream, each produced metric key has a definition that names its analyzer, each definition has exactly one analyzer, and without the aim stream no analyzer runs

### Requirement: FR-EXT-005 Reserved channel codes and the sensor announcement
The station SHALL reserve the binary channel codes `0x04` to `0x0F` for future station channels and the codes from `0x10` for `sensor.<kind>` streams, SHALL announce the channel table with `sensor_first` in `welcome`, and SHALL validate a `sensor.announce` message and answer it with `not_implemented` in v1.

Priority: M (Must) · Milestone: M4 · Ref: 17 §3.5 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a client sends `sensor.announce` with `stream_kind` `hr.bpm.v1`, a `device` object and `channel_code` 16
- **THEN** the station answers with the code `not_implemented` and streams nothing

#### Scenario: Invalid announce
- **WHEN** a `sensor.announce` has a `stream_kind` without the `.v<n>` suffix or with capital letters, a `device` that is not an object, or a `channel_code` below 16 or above 255
- **THEN** the station answers with the code `invalid_args`

#### Scenario: Client binary frames
- **WHEN** a client sends a binary frame with the code `0x10`, or with the station code `0x01`
- **THEN** the station answers `not_implemented` for the sensor code and `invalid_frame` for the station code

### Requirement: FR-EXT-006 One device card for all sources
Settings → Devices SHALL show every source of the station as the same device card: connection state, battery and signal when the source reports them, errors, devices with transport and availability, streams with their rates, and the number of controls. A new source kind SHALL need no UI change.

Priority: M (Must) · Milestone: M6 · Ref: 18 §7 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station lists a connected camera with 2 controls and an `aim.v1` stream at 100 Hz, a lost microphone, and a sensor kind `heart_rate` with battery 81.6 % and signal 64 % (`web/e2e/deviceManager.spec.ts`)
- **THEN** Settings → Devices shows three cards of the same pattern: the camera "Connected" with "aim.v1 at 100 Hz" and "2 controls", the microphone "Not connected" with its error, and the sensor with "Battery 82 % Signal 64 %" and "hr.v1, irregular"

#### Scenario: Source list
- **WHEN** the station answers `GET /api/v1/devices/sources` in simulator mode and with the native adapters (`crates/oosst-station/src/sources.rs`)
- **THEN** each source gives its devices, status, controls and streams through the one adapter interface (FR-EXT-002)

#### Scenario: Absent device
- **WHEN** the capture and the device watcher both find that the selected camera is not connected (`fr_ext_006_an_absent_device_gives_one_message`)
- **THEN** the card shows the message "Camera … is not connected" one time

### Requirement: FR-EXT-004 Generic timeline-lane component able to plot any numeric stream
The web client SHALL have one timeline-lane component that plots any list of time-stamped numeric series, with a label, a unit, optional reference lines and optional time markers. Each History shot lane SHALL use this component.

Priority: S (Should) · Milestone: M8 · Ref: 18 X6 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Any numeric series
- **WHEN** the component gets a series of (t_us, value) pairs with a label and a unit, where some values are `null`
- **THEN** it plots the series against the time relative to the shot, with a gap at each `null` value, and shows the label and the unit

#### Scenario: History lanes use the component
- **WHEN** a user opens a stored shot in History
- **THEN** the distance, X/Y, speed and audio lanes are instances of the same lane component
