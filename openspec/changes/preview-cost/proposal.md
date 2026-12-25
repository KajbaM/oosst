## Why

The camera preview of an MJPEG camera must go to the client as the camera sent it (docs/08 §8.2). During a session, the station encoded each preview frame again for each client, also a frame that it had already sent. This costs processor time on the Raspberry Pi 4, and the picture was grey.

## What Changes

- A preview client that shares the capture of a session gets the MJPEG frame of the camera. A client with a smaller width limit gets the reduced frame as before.
- Each client gets a frame at most once. The age limit of a frame is the limit of the change `device-faults`, so a camera with 5 fps also gives its frames to a client that asks for few frames.
- The diagnostics count the frames that a slow client does not get in `preview_skipped`. This count is not in the dropped frames of the footer, because the camera lost no frame.
- The capture thread wakes the vision thread with each frame. Before, the vision thread looked for a frame each millisecond.
- The preview thread waits for the time of the next preview frame, at most 5 ms.
- The end of the capture wakes both threads, so a capture does not end later than before.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `coach-view`: FR-COACH-002, the preview of an MJPEG camera.

## Impact

- `oosst-station`: `camera.rs`, `camera/platform.rs`.

Measured with a release build and a simulated MJPEG camera (640×480, 100 fps, audio on), as processor time for each second:

| Computer | Part | Before | After |
|---|---|---|---|
| Development computer, 2 preview clients | Async runtime | 72 ms | 14 ms |
| Development computer, 2 preview clients | Complete station | 170 ms | 117 ms |
| Development computer, no preview | Vision thread | 88 ms | 76 ms |
| Development computer, no preview | Longest wait of a frame for the vision thread | 1.1 ms | 0.4 ms |

On a Raspberry Pi 4 with 2 preview clients, the async runtime used 368 ms before and 53 ms after. This measurement includes the changes `live-loop-cost` and `vision-cost`.
