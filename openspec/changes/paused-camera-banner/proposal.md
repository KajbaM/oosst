# Proposal: paused-camera-banner

## Why

The station stops the session capture of the camera when the session is not `running` (`crates/oosst-station/src/main.rs`, camera step). A paused session therefore has no camera frames, and the camera link goes to `idle`. This behaviour is correct: pause stops the tracking, and docs/14 §10 tells the user to pause the session when a camera loss takes long.

The Live page counts `paused` as a live state and shows the device banners. With no frames, it shows the error banner "Camera lost: no frames from <camera>." during each pause. The camera is not lost. We saw the banner on Windows 10 and on Linux (2026-12-08, `windows-support` VM checks): the diagnostics showed `running: false` and the link `idle` for the whole pause.

A false error banner teaches the user to ignore the real one (A10, NFR-USA-005).

## What Changes

- While the session is paused, the Live page does not show the "no frames" banner and the frame rate warning for the camera. These two banners need a running capture.
- The camera loss banner (link `lost`) and the microphone banners do not change. They also show during a pause.
- FR-CAP-008 gets a scenario for the paused session.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `capture`: FR-CAP-008 gets the scenario "Paused session". The requirement text does not change.

## Impact

- `web/src/deviceBanners.ts`, `web/src/stationStatus.ts` and their tests.
- No station, protocol or settings change.
