## Why
On 2026-12-20 a camera on a Raspberry Pi 4 delivered 120 fps for a mode of 60 fps (see `camera-mode-frame-rate`). The station showed `delivered_pct` 200 % but gave no warning, because FR-CAP-012 warns only when the rate is too low. A camera that delivers more frames than the mode requests did not apply the mode. The pipeline then gets more frames than the user selected, and the frame period of the trace is wrong. The project owner asked on 2026-12-20 for a warning when the rate is too high.

## What Changes
- The core rate check gets the flag `high`: the delivered rate is above `200 - ui.footer.fps_warn_pct` % (default 105 %) of the requested rate. The limit mirrors the low limit, so no new setting is necessary (A3).
- The camera performance `rate` and the readiness item of the camera carry the flag (`high`, `rate_high`). A high rate makes the readiness item `warn`.
- The UI shows a banner with both rates and the advice to select the mode again, a readiness line, and "above the requested rate" on the Camera page.

## Impact
Capabilities: capture (FR-CAP-012). Code: `crates/oosst-core/src/devices/rate.rs`, `crates/oosst-station/src/camera.rs`, `crates/oosst-station/src/readiness_api.rs`, `web/src/deviceBanners.ts`, `web/src/readiness.ts`, `web/src/CameraSettings.tsx`, `web/src/types.ts`, `web/src/i18n.ts`. API: new fields `rate.high` in the camera performance and `rate_high` in the camera item of `GET /api/v1/readiness`; docs/17 names them.
