## MODIFIED Requirements

### Requirement: FR-CAP-009 Enumerate and select audio inputs
The station SHALL list the audio inputs with stable ids and SHALL open the selected input. With `auto` (the default) it SHALL prefer the microphone of the selected camera, else the system default, and SHALL open the camera microphone when it appears. A running capture SHALL follow a new selection. A camera session SHALL open the input, unless the user stopped it. A lost selected input SHALL never be replaced with another input.

Priority: M (Must) · Milestone: M6 · Ref: 09 §2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the inputs are "Monitor of WN Camera", "Built-in Audio Analog Stereo" and "WN Camera Mono" (`crates/oosst-core/src/devices/identity.rs`)
- **THEN** `auto` with the WN camera opens "WN Camera Mono" as the camera microphone, `auto` without a camera opens the system default, `default` opens the system default, `mic:Built-in Audio Analog Stereo` opens that input, and the lost `mic:Gone` is `Missing`

#### Scenario: Input ids
- **WHEN** the inputs are "Mic", "WN Camera Mono" and "Mic" (`crates/oosst-core/src/devices/identity.rs`)
- **THEN** the ids are `mic:Mic`, `mic:WN Camera Mono` and `mic:Mic#2`

#### Scenario: Camera microphone by USB identity
- **WHEN** a sound card has the USB identity of the camera (`crates/oosst-core/src/devices/identity.rs`, `crates/oosst-station/src/camera/sysfs.rs`)
- **THEN** its input wins over a name match, a card of the same model with the serial `SN9` is not this camera, an onboard card has no USB identity, and the short camera name "Cam" matches no input

#### Scenario: No input at all
- **WHEN** no audio input is connected, for example after the unplug of the only USB microphone (`crates/oosst-core/src/devices/identity.rs`, `crates/oosst-station/src/audio/input.rs`)
- **THEN** `auto` and `default` are `Missing`, with or without a camera, and the loss reason is "Microphone lost: no audio input is connected"

#### Scenario: Camera microphone returns
- **WHEN** the selection is `auto`, the capture runs on the system default because no camera microphone was found, and then the camera microphone is listed again, after a replug or after a later selection of the camera (`crates/oosst-core/src/devices/identity.rs`, `crates/oosst-station/src/audio.rs`)
- **THEN** the station opens the camera microphone within 2 s, and the selections `default` and `mic:<name>` never change the running input

#### Scenario: A camera session opens the microphone
- **WHEN** no capture runs and the user starts a camera session, then stops the capture and starts another camera session (`crates/oosst-station/tests/session_microphone.rs`, `crates/oosst-station/src/audio_tests.rs`)
- **THEN** the station opens the selected input for the first session without a command of the user, tries again each second when the open fails, and does not open it for the second session

#### Scenario: The user stops the microphone during an open
- **WHEN** a session or the supervisor decides to open the input, and the user stops the capture before the open (`crates/oosst-station/src/audio_tests.rs`)
- **THEN** the input stays closed until the user starts it

#### Scenario: Failed start command in a session
- **WHEN** a camera session wants the input, a start command for a missing input fails, and the session ends (`crates/oosst-station/src/audio_tests.rs`)
- **THEN** the station does not try to open an input again

#### Scenario: Start command during a retry of the supervisor
- **WHEN** the supervisor decides to open the lost input again, and the user starts another configuration before the open (`crates/oosst-station/src/audio_tests.rs`)
- **THEN** the configuration of the user stays open

#### Scenario: Another selection
- **WHEN** a capture runs and the selected input changes to an input that is not connected, for example with another equipment profile, and then back to the first input (`crates/oosst-station/src/audio_tests.rs`)
- **THEN** the former input stops and the link is `lost` for the new input, and then the first input runs again; without a wanted capture, or after a stop of the user, a new selection opens no input

#### Scenario: Another camera
- **WHEN** `auto` runs on the microphone of the camera and the user selects another camera, with or without a microphone (`crates/oosst-core/src/devices/identity.rs`)
- **THEN** the station opens the microphone of the new camera or the system default, and `default` and `mic:<name>` keep their input
