## MODIFIED Requirements

### Requirement: NFR-LAT-003 Audio input buffering (device and adapter) ≤ 20 ms
The station SHALL request an audio input buffer of at most 20 ms (device periods) and SHALL add no buffer in the adapter: each period goes to the worker queue in the device callback. The audio status SHALL report the requested buffer.

Priority: S (Should) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station opens the native audio input (`crates/oosst-station/src/audio_tests.rs`)
- **THEN** it requests 3 periods of 256 frames at 48 kHz, which is 16 000 µs, and `requested_buffer_us` in the audio status is 16 000
