# Capture

## ADDED Requirements

### Requirement: FR-CAP-015 The sound of the speakers is not a microphone
The station SHALL NOT use the monitor source of an output for the selections `auto` and `default`. When the system uses such a source as its default input, the station SHALL report the microphone as lost with the reason, and SHALL open the input again when the system has a microphone. The user SHALL still be able to select a monitor source by its name.

Priority: M (Must) · Milestone: M9 · Ref: 09 §2

#### Scenario: Computer without a microphone
- **WHEN** the only input is "Monitor of WN Camera" (`crates/oosst-core/src/devices/identity.rs`)
- **THEN** `auto` and `default` are `Missing`, and the selection of this input by its name opens it

#### Scenario: The microphone goes away
- **WHEN** a capture runs on the system default, and the sound server connects its stream to "Monitor of Speaker" (`crates/oosst-station/src/audio/input.rs`)
- **THEN** the capture ends with the reason "Microphone lost: the computer has no default microphone and uses the sound of its speakers. Connect or select a microphone"
