## Why
Four detection settings are in camera pixels: `gate.jump_px` (default 6), `d1.r_min_px` (10), `d1.r_max_px` (300) and `d2.inlier_tol_px` (1.0). One pixel value means a different distance in each camera mode: 6 px is 0.9 % of a 640 px image and 0.3 % of a 1920 px image. A user who changes the resolution must set these values again. The project owner decided on 2026-12-16 that these settings are relative to the camera image, in percent of the image width.

## What Changes
- Replace the four settings with `gate.jump_pct`, `d1.r_min_pct`, `d1.r_max_pct` and `d2.inlier_tol_pct`, in percent of the image width. The core converts them to pixels with the width of each frame.
- The new defaults keep the former behaviour at the reference width 1280 px: `gate.jump_pct` 0.5, `d1.r_min_pct` 0.8, `d1.r_max_pct` 25, `d2.inlier_tol_pct` 0.08.
- Settings migration (A10, A12):
  - A stored value that is equal to the former default becomes the new default.
  - Another stored value converts with the width of the saved camera mode, or with 1280 px when no mode is saved.
  - The station logs each converted key with the old and the new value.
- The stored settings of a session convert with the image width of the session calibration, so a recompute keeps its result.
- The UI shows the unit "% of image width" and, when a camera mode is active, the value in px of that mode.
- Update docs/design 08 §4 to §6, appendix A and the user guide.

## Impact
Capabilities: detection (FR-DET-001, FR-DET-002, FR-DET-008). Code: `oosst-core` settings, D1, D2 and the tracker gate; the station settings migration; the generated settings schema; the detection settings UI.
