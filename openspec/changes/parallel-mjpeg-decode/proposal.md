## Why
A camera with more pixels gives a better measurement of the target, but the decode of a large MJPEG frame takes long. One thread decoded and tracked all frames. On a Raspberry Pi 4, a 1920×1080 frame took 28 ms (decode 23.5 ms, tracking 4.7 ms), so the station could process 35 frames per second. A camera at 60 fps lost the other frames. The other processors of the computer had no work.

## What Changes
- The vision thread decodes each frame itself while it has the time. This is the usual case, for example 640×480 at 100 fps, and it does not change.
- When the time for a frame is more than 80 % of the frame period and at least 2 frames wait, up to 3 helper threads (2 on a computer with 4 processors) decode the next frames at the same time. Below 50 %, the vision thread decodes alone again.
- The tracker gets the frames in their order, so the results do not depend on the helper threads.
- The diagnostics show the number of helper threads.

## Impact
Capability: nfr-performance (new requirement NFR-PERF-018). Code: `camera/decode_ahead.rs` (new), `camera/platform.rs`, `camera.rs`, `DiagnosticsView.tsx`. The threads `cam-decode-N` start only when the station needs them. No new setting.
