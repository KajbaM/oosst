## Why

A replay must give the same result on each computer (FR-DATA-009). On a computer with a slow disk, `replay` could still fail with "cursor jumps". The golden gate of a CI run on Windows failed for this reason on 2026-12-30.

The session actor waits for each write to the library. The input loop then waits for the session actor. During this time, the vision thread can process more than 512 frames, and the frame history overwrites samples that the input loop did not read.

## What Changes

- When 256 samples wait for the input loop of a session, the vision thread of a lossless source waits. A lossless source is the dataset camera of `replay` or the simulated camera of `record-raw --simulate`.
- A live source never waits (A4). Its overwritten samples are counted, as before.

## Capabilities

### Modified Capabilities

- `data-storage`: FR-DATA-009 gets the scenario "Replay with a slow input loop".

## Impact

- `crates/oosst-station/src/camera/`: `counters.rs`, `live_samples.rs`, `vision_loop.rs`.
- `docs/design/19-testing-and-quality.md` §3.2.
