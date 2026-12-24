# Proposal: preview-stays-visible

## Why

The preview scrolls out of view when the user goes to the camera controls, so the user does not see the effect of a control (GitHub issue 156). A change of the capture mode also closed the preview.

## What Changes

- On a wide screen, the camera preview is in a column at the right and does not scroll with the settings.
- On a narrow screen, a running preview stays at the top with a limited height.
- A change of the capture mode does not stop the preview.

## Capabilities

### Modified Capabilities

- `settings`: FR-SET-013.

## Impact

- `web/src/CameraSettings.tsx`, `web/src/CameraPerformanceRow.tsx` (new), `web/src/SettingsNav.css`.
- The threshold, Find target, the scale lock, the zero, the preview limits and the counters move from the preview to the settings beside it. Their names and their function do not change.
- Docs: `docs/design/13` §7.1, `docs/user/setup/camera-and-microphone.md`.
- No change of the station.
