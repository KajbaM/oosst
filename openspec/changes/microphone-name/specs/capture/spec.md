# Capture

## ADDED Requirements

### Requirement: FR-CAP-014 Name of the microphone that the system uses
When a capture runs on the system default input, the audio status, the Sound page and the readiness checklist SHALL name the microphone that gives the sound, when the system tells it. When the system moves the capture to another microphone, the name SHALL change within 6 s, the UI SHALL show a banner and the log a line with both microphones, and the relative level gate G5 SHALL start again.

Priority: S (Should) · Milestone: M9 · Ref: 09 §2

#### Scenario: The system moves the capture
- **WHEN** a capture runs on the default input, and the sound server connects its stream to the input `a`, then to no input, then to `b` (`crates/oosst-station/src/audio/input.rs`)
- **THEN** the status has the microphone `mic:A`, then still `mic:A`, then `mic:B`, and the next sounds have the input id `mic:B`

#### Scenario: Banner after a move
- **WHEN** the system used "USB microphone" at the start of the capture and uses "Headset" now (`crates/oosst-station/src/audio/input.rs`, `web/src/deviceBanners.test.ts`)
- **THEN** a banner of the running session names both microphones and the setting to correct it, and the banner ends when the system uses the first microphone again

#### Scenario: Selected microphone
- **WHEN** a capture runs on the selected input `mic:A` (`crates/oosst-station/src/audio/input.rs`)
- **THEN** the status has no other microphone, and the rules of FR-CAP-009 apply

#### Scenario: Name on the Sound page
- **WHEN** the status has the default input without a microphone name, then with the microphone "Headset" (`web/src/AudioSettings.test.tsx`)
- **THEN** the line is "Input System default input · system default", then "Input Headset · system default"

#### Scenario: Name in the readiness checklist
- **WHEN** the microphone "Headset" gives the sound (`crates/oosst-station/src/readiness_api.rs`, `web/src/readiness.test.ts`)
- **THEN** the microphone line of the checklist is "Running: Headset"

#### Scenario: Audio library without a sound server
- **WHEN** the audio library does not use PulseAudio (`crates/oosst-station/src/audio/source.rs`)
- **THEN** the stream has no server id; on Windows the default input of the input list gives the name, and else the status has no name
