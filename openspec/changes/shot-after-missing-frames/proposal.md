# A shot after missing camera frames counts

## Why

The gate "Gun aims at the target" (G4) needs 300 ms of tracking before a shot. A gap longer than `trace.gap_break_ms` (40 ms at 100 fps) starts this time again. The gate does not see a difference between two causes of a gap:

- The camera gives frames, and the frames show no target. The gun does not aim at the target. The gate must reject a sound, for example the noise of a reload.
- The camera gives no frames, for example because the computer is busy for 50 ms. The station knows nothing about the aim in this time.

In the second case the station rejects a real shot with `not_aiming`, although it saw the aim on the target before and after the gap. A lost shot is the worst error for the user. Two tests of the station failed for this reason on a computer with a high load (`rapid_fire_devices`, `slow_commit`), and a third test uses a light scenario to prevent it (`calibration_wizard`).

## What Changes

- A gap without frames does not start the tracking time again. The time of the gap does not count: the station still needs 300 ms with a visible target.
- The longest gap of this kind is `trace.trace_gap_ms` (1500 ms). A longer gap ends the aiming episode, as before.
- A gap with frames that show no target works as before.
- The rule for the position does not change: the shot still needs samples near its time (FR-SHOT-006).

## Capabilities

### Modified Capabilities

- `shot-detection`: new requirement FR-SHOT-017.

## Impact

`crates/oosst-core/src/audio/context.rs`, `crates/oosst-station/src/camera/live_samples.rs`; docs/09 §5. Scores and positions of accepted shots do not change. No new setting.
