# Proposal: shot-time-record

## Why

The shot row keeps the shot time, the sound onset and the A/V offset, so that a person can check and repeat the shot time (`docs/design/09` §7 step 5). Three of these values were wrong in some sessions:

1. The shot decision uses the A/V offset of the calibration version. The row stored the offset of the app settings. After a tap test the two values are different.
2. The session state keeps the last 200 sound events. When an older shot changed after that, the row lost its onset: the onset became equal to the shot time.
3. A change of the shot delay moved the shot, but the row kept the old shot time.

The scores and the positions were not affected.

## What Changes

- Each audio decision carries its A/V offset. The sound event and the shot of the session state keep it, and the shot keeps its onset (`t_onset_us`, `av_offset_us`).
- The shot row takes these values from the shot. It follows a new shot time. An unknown onset or offset does not replace a stored value.
- A promoted shot takes the onset and the offset of its sound event.

## Capabilities

### Modified Capabilities

- `shot-detection`: FR-SHOT-008.

## Impact

- Code: `shot_decision.rs`, `session_actor` (`mod.rs`, `shots.rs`, `view.rs`, `storage.rs`), `history/rows.rs`.
- Protocol: two optional fields in the shot and one in the sound event of the session state. Old snapshots stay readable. No schema change.
- Stored sessions do not change. Their rows keep the old values.
