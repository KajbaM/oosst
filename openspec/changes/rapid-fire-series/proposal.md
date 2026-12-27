## Why

The presets for 25 m rapid fire (5 shots in 8, 6 and 4 s) and for the 25 m standard pistol (5 shots in 20 and 10 s) cannot be completed (Q-TRK-6). After each shot, the aim must leave the target for 1.5 s before the station accepts the next shot. In these series the gun stays on the target, so the station refuses the shots 2 to 5.

## What Changes

- In a rapid-fire window with shots left, the station accepts the next shot without a target exit. The shots share one trace and one episode.
- A rapid-fire window has 2 or more shots and at most 10 s for each shot. The new advanced setting `trace.rapid_fire_shot_s` changes this limit; 0 switches the rule off.
- The metrics of a shot use only the samples after the previous shot.
- Each other window and each other phase keeps the target exit.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `tracking`: several shots in one trace in a rapid-fire window (FR-TRK-006, new requirement).

## Impact

- Core: `trace.rs`, `session/shots.rs`, `metrics/analyzers.rs`, settings schema (one new key with a default).
- Station: shot decision, episodes, field `more_shots_until_us` of `shot.created`.
- Web: the live trace, one field in Settings.
- Stored sessions: no change of the format. The metrics of a stored shot change only when its trace also contains an earlier counted shot.
