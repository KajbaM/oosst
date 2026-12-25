## Why

Some tests passed in CI only on the second try. A look at the failures of 2026-12-24 found two defects of the station behind them:

- `FR-SHOT-001 configures native threshold capture` (run 51657323542) expected the threshold −29 dBFS and got −30. The Sound page reads the station each second. A read that started before a change gives the old value, and its answer can come after the answer to the change. The page then showed the old value again. "Start capture" sends all values of the page, so it also stored the old value.
- `fr_cap_002_the_session_thread_opens_the_camera_again` (run 51674219702): a preview client that came during a mode change opened the camera again before the session did. The capture of the session then ran on a thread without the raised priority (NFR-PERF-011), until the next start of the camera.

## What Changes

- The Sound page does not use an answer that is older than the last change.
- A preview client that comes while a mode change stops the camera of a session waits for the session, as the other preview clients do. It waits 3 s at most.
- The section "Flaky tests" of `openspec/GAPS.md` has the new causes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `shot-detection`: FR-SHOT-013, a scenario for a late answer.
- `nfr-performance`: NFR-PERF-011, a scenario for a new preview client during a mode change.

## Impact

- `web/src/AudioSettings.tsx` and `crates/oosst-station/src/camera/platform.rs`. No change of the settings or the messages.
