## Why

The Camera page had its own rule for the mode of a camera that never started. The station has another rule. For a camera without 640×480, the page showed the largest size, but the station opened the size that is nearest to 640×480.

After the selection of another format or size, the page took the first frame rate of the list. The user lost the selected frame rate, and after a new format also the selected size.

## What Changes

- The station gives the mode that the camera uses or opens in: `start_mode` in the answer of `GET /api/v1/devices/cameras/{id}/modes`. The page has no rule of its own.
- A new format or a new size keeps the size and the frame rate when the camera has them. Else the page takes the nearest size, and the highest frame rate that the USB link can move.
- The mode selection is a component of its own (`CameraModePicker.tsx`).

## Capabilities

### Modified Capabilities

- `capture`: FR-CAP-002, two scenarios.

## Impact

- `crates/oosst-station/src/camera/devices.rs`, `camera_api.rs`.
- `web/src/CameraSettings.tsx`, `CameraModePicker.tsx`, `cameraModes.ts`, `PreviewPage.tsx`.
- `docs/design/17`.
