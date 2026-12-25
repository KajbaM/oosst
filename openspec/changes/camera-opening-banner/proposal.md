## Why

On 2026-12-25 an e2e screenshot showed the red banner "Camera lost: no frames from oosst-sim-camera." in the first second of a new camera session. The camera was not lost: the station still opened it. The same banner can show when a paused session continues.

There are two causes:

- `deviceBanners` took each camera that does not run as a lost camera. A capture that starts is also not running.
- The test for a camera without new frames compares the last three answers of the diagnostics. It also used answers from before the session, where no frame can come.

A warning without a problem makes the user ignore the real warnings.

## What Changes

- The Live view shows no camera banner while the station opens the camera. A failed open gives the link status `lost`, and its banner shows at once, as before.
- The test for a camera without new frames uses only answers of the same running session. A camera that starts and gives no frame still has the banner after three answers (4 s).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `capture`: FR-CAP-008, new scenario for the start of a session.

## Impact

- `web/src/deviceBanners.ts`, `web/src/stationStatus.ts` and their tests. No change of the station.
