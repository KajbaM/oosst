## MODIFIED Requirements

### Requirement: FR-CAP-009 Enumerate and select audio inputs
The station SHALL list the audio inputs with the stable ids `mic:<name>` (duplicates numbered `#2` and up) and SHALL open the selected input. With the selection `auto` (the default) it SHALL prefer the microphone of the selected camera, found by USB identity or by name, else the system default. It SHALL never replace a lost selected input with another input. With no audio input at all, every selection SHALL be lost with the reason "Microphone lost: no audio input is connected".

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
