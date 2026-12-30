## Why

The camera sees no target each time that the shooter lowers the gun. The station then searches the full frame. At 640×480 it searches twice: first in two steps (FR-DET-015), and then with the detector on the full frame, because the two steps found nothing. On an empty image, the second search is up to 70 % of the search time.

On a Raspberry Pi 4 with a real camera at 100 fps, a frame without a target needed 7.8 ms and a frame with a target 3.4 ms (2026-12-30). A slower computer drops frames in this state.

## What Changes

- In a camera stream, the direct search of the full frame runs only on each third frame after a miss. When it finds a disc, it runs on each frame again.
- The two steps run on each frame, as before. They find almost each disc.
- A disc that only the direct search finds comes at most two frames later.
- The survey for a wrong object, the search in single images and the search with an open debug view do not change.

## Capabilities

### Modified Capabilities

- `detection`: FR-DET-015 permits the pause of the direct search in a camera stream.

## Impact

- `crates/oosst-core/src/vision/search.rs`, `crates/oosst-station/src/camera/vision_loop.rs`.
- `docs/design/08-vision-pipeline.md` §3.
