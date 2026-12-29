# Full-frame search that keeps the camera rate

## Why

A user tested a camera with 1920×1080 at 120 fps in dim light. The tracker started correctly. Then it lost the target, the station dropped frames, and the tracker did not find the target again.

The cause is the search of the full frame. It runs on each frame without a valid detection in the predicted area, and it uses the full resolution. Sensor noise makes thousands of small dark areas, and each step of the detector then needs more time. One detector call on a synthetic 1920×1080 frame of a dim room (frame period at 120 fps: 8.3 ms):

| Threshold | Noise σ | Predicted area | Full frame before | Full frame now |
|---|---|---|---|---|
| Otsu | 4 | 0.4 ms | 1.6 ms | 2.0 ms |
| Otsu | 25 | 0.7 ms | 4.6 ms | 2.3 ms |
| Adaptive | 4 | 0.8 ms | 10.5 ms | 3.0 ms |
| Adaptive | 25 | 3.7 ms | 65 ms | 5.7 ms |

A search that is slower than the camera fills the frame queue. The station then drops frames, so the target moves farther between two processed frames, and the search continues. The log of the user has a mean of up to 232 ms for each frame.

The full frame also found less: the disc is a very small part of the histogram. With paper 70, black 30 and noise σ 15, Otsu found the disc in 1 of 5 full frames and in 5 of 5 predicted areas.

## What Changes

- The full-frame search of a large frame has two steps. It finds possible discs in a reduced image, where each pixel is the mean of a block. Then the configured detector confirms at most 4 of them in small areas of the full-resolution frame.
- The scale lock and the wizard use the same search for one frame.
- A frame of 640×480 is not reduced, so its results do not change (`round-object-search` changed this later).

No setting, no data format and no protocol message changes. `tracking.acquire_downscale` stays the reduction of D3.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `detection`: new requirement FR-DET-015.

## Impact

`crates/oosst-core/src/vision/search.rs`, `crates/oosst-station/src/camera/platform.rs`, `docs/design/08-vision-pipeline.md` §3.
