## Why

The camera preview was an image element with a multipart stream. WebKit, the engine of Safari on the iPad, does not close the connection of such an image after the page removes it. In a test it stayed open for more than 60 s. A browser has 6 connections to a station. So after 6 opened and closed previews, no preview starts, and other requests wait too. Chromium and Firefox close the connection at once.

An image element also does not report a stream that breaks. After a loss of the camera, the last picture stayed in view without a message.

## What Changes

- The station gives the preview also with `framing=length`: the length of each picture, then the picture. The multipart stream does not change.
- The UI reads this stream with `fetch` and ends it when the preview closes. All three browser engines then close the connection at once.
- A stream that breaks opens again, so the preview continues when the camera returns. If the camera does not return, the preview shows the reason of the station.
- A browser that decodes slowly shows the newest picture and drops the pictures between.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `coach-view`: FR-COACH-002, the end of a preview in each browser and a preview that breaks.

## Impact

- `oosst-station`: `camera_api.rs`. `web/`: `previewStream.ts`, `CameraPreview.tsx`.
- Open: the check on a real iPad (release checklist, docs/19 §8).
