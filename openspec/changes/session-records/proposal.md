## Why

A review on 2026-12-25 found three defects in the records of a session.

1. **Rejection counts.** The sound gates of the station and the session engine refuse shots with the same reasons, for example `preview`. The count of the engine replaced the count of the gates, so rejections were lost (A10).
2. **Session that never started.** When a client made a new session while a match waited for Start, the first session stayed in the library as `created`. History refused to delete it, and the next start of the station showed it as recovered.
3. **Recovered session.** When the station stopped during a pause, the stored pause and the stored phase never got an end.

## What Changes

- The station counts each refused decision one time, where it logs the decision.
- A new session cancels a session that waits for Start, as Cancel does.
- After a restart, the open pause and the open phase of a recovered session end at the last stored time of the session.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `sessions`: FR-SES-002, two scenarios.
- `shot-detection`: FR-SHOT-009, one scenario.

## Impact

- `crates/oosst-station/src/session_actor/` (`lifecycle.rs`, `shots.rs`, `storage.rs`) and `history/mod.rs`. No change of the API, the database schema or the settings.
