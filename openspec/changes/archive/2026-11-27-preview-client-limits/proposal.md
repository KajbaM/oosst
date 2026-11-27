# Proposal

## Why

`preview.max_fps` and `preview.max_width` (scope client, apply live) were in the settings schema, but no part of the station or the UI read them (A10). The preview always ran at 25 fps and at the full camera width. docs/08 §8.2 limits the preview to `preview.max_fps` and to a width of at most 640 px.

A second defect: a preview client that shared the capture of another preview client lost its stream when that client left.

## What Changes

- The MJPEG preview stream `GET /api/v1/devices/cameras/{id}/preview` takes `max_fps` and `max_width` as query parameters. A missing value takes the schema default. A value outside the schema range gives 400 with the validator error.
- The station sends at most `max_fps` frames per second to the client. A frame wider than `max_width` is reduced with an integer box filter. An MJPEG camera frame that is not wider than the limit goes to the client as the camera sent it.
- Settings → Camera shows the two limits of this browser below the preview. They are view settings `oosst.v1.view.preview.*`; a change opens a new preview stream.
- A client that shared a capture starts the capture again when the capture stops while the client still reads.

## Capabilities

### Modified Capabilities

- `settings`: FR-SET-001.

## Impact

Station `camera/preview.rs` (new), `camera/platform.rs`, `main.rs`, tests `preview_limits.rs`; web `previewLimits.tsx` (new), `CameraPreview.tsx`, `CameraSettings.tsx`, `i18n.ts`, `styles.css`, `settingsCoverage.test.ts`, e2e `previewLimits.spec.ts`; docs/08 §8.2, docs/13 §1.1, docs/17 §3.5.3.
