## Why

The Camera page held the answers of the station in 14 states and changed them in 7 effects. It read the stored camera values and the app settings two times when it opened. The error of one failed read of the frame rates stayed until the user selected another camera.

## What Changes

- The page reads the cameras, the targets, the stored values, the modes, the settings and the frame rates with `useLoad` (change `view-loads`). The selected camera, the active mode and the calibration come from these answers, so they cannot differ from them.
- `useLoad` can change a part of the shown data after a command, and it gives a read the data of the read before it.
- `useCameraPerformance` uses the same hook.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `capture`: FR-CAP-001 has two more scenarios.

## Impact

- `web/src`: `CameraSettings.tsx`, `CameraControls.tsx`, `cameraPerformance.ts` and `useLoad.ts`. No change of the API.
