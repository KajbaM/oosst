# Proposal

## Why

NFR-LAT-003 (audio input buffering ≤ 20 ms) has the migration placeholder. The station asked for periods of 256 frames at 48 kHz but left the period count to the miniaudio default, and no test checked the buffer.

## What Changes

- The capture asks for 3 periods of 256 frames at 48 kHz (16 ms) through named constants (`crates/oosst-station/src/audio.rs`). The audio status reports `requested_buffer_us`.
- A test checks that the requested buffer is at most 20 ms. The adapter adds no buffer: each period goes to the worker queue in the callback.
- A concrete scenario replaces the placeholder. `LIMIT` goes down by 1.
- Not measured: the buffer that a real device grants; that is a hardware check.

## Capabilities

### Modified Capabilities

- `nfr-latency`: NFR-LAT-003.

## Impact

`crates/oosst-station/src/audio.rs`, `audio_tests.rs`, `openspec/specs/nfr-latency/spec.md`.
