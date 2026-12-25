## Why

When the preview got no picture, the Camera page showed only "Camera preview failed. Check the selected mode and device access." The station knew the reason, for example "permission denied. Add this user to the video group, then sign out and back in.", but it wrote the reason only to the log. A user without the log could not find the next step.

## What Changes

- The preview answers when the first frame or the first error is there. An error gives 503 with the reason as text. Before, each answer was 200 and an error closed the stream.
- An image element does not tell the text of an error. So the Camera page and the preview window ask for the reason after an error and show it.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-usability`: NFR-USA-005, a scenario for the reason of a preview without a picture. This change comes after `camera-readiness`, which modifies the same requirement.

## Impact

- `oosst-station`: `GET /api/v1/devices/cameras/{id}/preview` in `main.rs`. Web: `CameraPreview.tsx`, `CameraSettings.tsx`, `PreviewPage.tsx`.
