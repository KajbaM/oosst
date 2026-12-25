## MODIFIED Requirements

### Requirement: FR-COACH-002 Camera preview panel with overlays and debug modes
The Coach view SHALL have a camera preview panel with the debug modes raw, mask, edges and roi. Vector overlays SHALL show the detected circle, the calibrated centre, the fps and the confidence. The client SHALL receive the preview stream only while the panel is visible.

Priority: M (Must) · Milestone: M7 · Ref: 13 §5.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Preview with overlay
- **WHEN** the camera preview panel is visible during a camera session
- **THEN** it shows the preview image with the detected circle, the calibrated centre crosshair, the fps and the confidence, in the debug mode raw, mask, edges or roi

#### Scenario: No stream while hidden
- **WHEN** the user hides the panel or leaves the Coach view
- **THEN** the client closes the preview stream and sets its debug mode to `raw`, and the station counts no preview frames for that client

#### Scenario: Preview of an MJPEG camera
- **WHEN** a session uses a camera with MJPEG 320×240 frames 60 ms apart, and a preview client with 25 fps shares the capture (`crates/oosst-station/src/camera/capture_tests.rs`)
- **THEN** the client gets the bytes of each frame as the camera sent them, and at most once; a client with the width limit 160 gets a JPEG of 160×120 px

#### Scenario: Preview client that does not read
- **WHEN** a preview client that shares the capture of a session does not read its frames
- **THEN** `camera.performance.preview_skipped` of `GET /api/v1/diagnostics` counts each frame that the client does not get, and the counts of lost camera frames do not change

#### Scenario: Closed preview in each browser
- **WHEN** the user opens and closes the preview seven times in Chromium, Firefox or WebKit (`web/e2e/cameraPreview.spec.ts`)
- **THEN** each preview shows a picture, and the browser still has a connection for the next request

#### Scenario: Preview stream that breaks
- **WHEN** the preview stream ends after a picture, for example because the camera or the network is away for a short time (`web/src/previewStream.test.ts`)
- **THEN** the preview opens the stream again and continues
- **AND WHEN** the station refuses the new stream for 5 s, because the camera does not return
- **THEN** the preview shows the reason of the station
