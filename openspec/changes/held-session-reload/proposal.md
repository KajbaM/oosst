## Why

The Live view holds a session after its end until the next session starts. A review on 2026-12-25 found defects when History changed this session in the meantime.

1. The user imported a file of the same session and selected Replace. The next edit of the session, for example of its notes, wrote the title, the tags, the episodes and the totals of the former session over the imported session.
2. A correction in History moved the rejected sounds of the session, but the held session kept their old places. A rejected sound that the user then promoted became a shot at the wrong place with a wrong score.
3. A changed shot delay went back to its former value at the next edit.

## What Changes

- After an import that replaces the held session, the station closes it in Live, as after a delete. History shows the imported session, and each later edit changes that session.
- After a History job, the held session also takes the sound events and the shot delays of the stored session.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `data-storage`: FR-DATA-005, the scenario of the held ended session.
- `calibration`: FR-CAL-014, one scenario. This delta contains the delta of the open change `zero-change-complete`.
- `analysis-parity`: FR-PAR-014, one scenario.

## Impact

- `crates/oosst-station/src/session_actor/` (`mod.rs`, `lifecycle.rs`). No change of the API, the database or the settings.
