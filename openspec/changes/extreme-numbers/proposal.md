# Extreme numbers get an answer, not a defect

## Why

Tests with random requests and prepared files found two places where an extreme number was not refused.

- A session file with a shot time near the limit of a 64-bit integer was imported. Each read of its metrics, its trace or its statistics then failed with 500, and the user could not edit the session. A wrong frame size of the samples had the same result for a recompute.
- A request for the simulator truth with an extreme time closed the connection without an answer.

The other sessions of the library were not affected.

## What Changes

- The import refuses a file with a number above 2^53, in a column, in JSON or as a time in a stream. It also refuses a frame size that the station cannot read.
- The times of the simulator truth have 32 bits. A larger time gives 400.

## Capabilities

### Modified Capabilities

- `data-storage`: FR-DATA-005.
- `simulator`: FR-SIM-002.

## Impact

`crates/oosst-station/src/history/file_values.rs`, `aim.rs`, `archive.rs`, `crates/oosst-station/src/sim/api.rs`. Session files that a station exported are not affected: no value of a station comes near 2^53. This is 285 years as a time in µs.
