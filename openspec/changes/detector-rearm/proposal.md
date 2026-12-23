# Proposal: detector-rearm

## Why

After a sound, the detector waited until the level was 6 dB below the trigger level of that sound. When a fan or a compressor started, its sound was the candidate, and its level never went below this limit. The detector then gave no candidate until the noise stopped or the capture started again. All shots in this time were lost, and nothing showed it. A change of `audio.hp_hz` also made a step in the signal of a microphone with a DC offset, and the detector took the step for a sound.

## What Changes

- The detector also arms again when the level is below the trigger level of now. The noise floor follows a new constant noise in about 2 s.
- A wait of more than 500 ms counts in the new detector counter `late_rearms`.
- A change of `audio.hp_hz` starts the detector as after a start of the capture.

## Capabilities

### Modified Capabilities

- `shot-detection`: FR-SHOT-001.

## Impact

- `crates/oosst-core/src/audio/onset.rs`: `rearm_level`, `disarm`, `DetectorStats::late_rearms`.
- `GET /api/v1/audio`: the detector counters have `late_rearms`.
- No change for a sound that ends.
