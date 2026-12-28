# Late samples do not break the trace

## Why

A user tested a camera with a larger image: 1920×1080 at 120 fps. The Live view showed single dots and no trace. The recorded session has 632 valid samples and 632 path breaks.

Two causes:

1. The input loop reported a target loss when the time of the newest **frame** was more than `trace.gap_break_ms` (40 ms) ago. The decode of a large frame took about 60 ms, so each sample was too old when it arrived.
2. The check for lost image data of an MJPEG frame was not optimised in a development build. It needed 14 ms for a frame of 325 kB. Frames with much sensor noise have up to 1 MB.

## What Changes

- The station reports a camera stall only when the camera gives no frame for the gap break, or when no sample comes for 1 s. A delay of the samples is no stall.
- The first poll of a session uses the time of the release, so late samples are not discarded.
- The luma decoder and the check for lost image data move to `oosst-codec`. A development build optimises this crate. The check reads a Huffman code and its extra bits in one step.
- The load test of NFR-PERF-018 can use large frames with restart markers.

No setting, no data format and no protocol message changes. A replay keeps its data clock (FR-DATA-009), so its results do not change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `tracking`: new requirement FR-TRK-007.

## Impact

`crates/oosst-codec`, `crates/oosst-station/src/camera.rs`, `camera/luma.rs`, `camera/platform.rs`, `inputs.rs`, `docs/design/08-vision-pipeline.md` §7 and §9.
