# Proposal: focus-indicator

## Why

A user of the station cannot adjust the focus of the lens well by eye (GitHub issue 155). The station measures the sharpness for the wizard step, but the camera preview does not show it. The measured edge width also stops at about 7.8 px for each strong blur, so it does not show the direction to the focus. With the spike filter off, the camera gives no value, and after a lost target the last value stays.

## What Changes

- The camera preview of the Settings view and the image-quality step of the wizard show a focus bar with the best value.
- The core measures the width of a soft edge with a longer profile and gives a focus value from 0 to 100 %.
- The camera measures the edge each 100 ms at each frame rate, also with the spike filter off. A lost target ends the value after 0.5 s.
- The contrast of a large disc uses fewer pixels, so the vision thread needs less time at a high resolution.

## Capabilities

### Modified Capabilities

- `calibration`: FR-CAL-003.

## Impact

- `crates/oosst-core/src/vision/quality.rs`, the vision thread of the station, `web/src/FocusMeter.tsx` (new), `web/src/cameraPerformance.ts` (new), the camera page and the wizard.
- API: `image_quality` of the camera performance has the new fields `focus_pct` and `focus_target_pct`.
- Docs: `docs/design/10` §6.2, `docs/design/13` §7.1, `docs/user/setup/camera-and-microphone.md`.
- No change of a stored format or of the edge width of a sharp image.
