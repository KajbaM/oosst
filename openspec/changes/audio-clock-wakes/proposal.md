# Proposal: audio-clock-wakes

## Why

Some audio systems give two or more periods in one wake. The station stamps each period with its arrival, so all periods of a wake except the last one have a late stamp. The clock model started its fit at the median of all stamps. With two periods of 5 ms in each wake, the median was between two groups, and each pair was more than 2 ms from the line. In a simulation of 12 s, the fit restarted 299 times and the drift was never available. The time of a shot sound then came from a few periods only.

## What Changes

- The fit starts at the earliest large group of stamps, because a stamp can be late but not early.
- The fit restarts only after 8 or more consecutive outliers that span 0.1 s or more. The periods after one long stall do not restart it.

## Capabilities

### Modified Capabilities

- `capture`: FR-CAP-010.

## Impact

- `crates/oosst-core/src/audio/clock.rs`.
- No change for an audio system that gives one period in each wake.
- On a system that gives more periods in each wake, the time of the sound can move by some milliseconds. The user repeats the A/V tap test there.
