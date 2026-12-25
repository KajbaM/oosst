## Why

The relative level gate (G5) rejects a sound that is more than 12 dB quieter than the median of the last accepted shots. Only a new session started this comparison again. When the user selected another microphone during a session, or the station changed to another one, the levels of the former microphone stayed. A quieter microphone then lost each shot of the session as "too quiet", and no accepted shot could correct the median.

## What Changes

- When a sound comes from another microphone than the shots before it, G5 forgets their levels and starts again after 3 accepted shots.
- A reconnect of the same microphone keeps the levels. The refractory time (G3) still applies.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `shot-detection`: FR-SHOT-004, one scenario.

## Impact

- `crates/oosst-core/src/audio/gates.rs`, `crates/oosst-station/src/audio.rs` and `shot_decision.rs`. No change of the API, the database or the settings.
