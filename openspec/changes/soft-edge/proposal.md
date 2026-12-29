# Large discs with a soft edge

## Why

A user tested a camera with a high resolution in dim light. The station found wrong objects and did not find the target. A measurement with synthetic frames shows one cause: more pixels can make the detection worse.

The scene had a paper level of 60, a black level of 18, a noise σ of 4 and an edge with a blur of 5 % of the disc radius. This blur comes from a lens that is not exactly in focus or from a moving gun. The station found the disc in each frame when its radius was 28 to 80 px. With a radius of 120 or 170 px it found the disc in no frame.

The cause: D2 needs an edge gradient of at least 4 levels per pixel. The same edge goes over more pixels in a larger image, so its gradient per pixel is smaller.

## What Changes

- When the result of D2 is weak, the disc is large and its edge is not sharp, D2 fits again on a smaller image. One pixel of this image is the mean of a block of pixels, so the edge is steeper and the noise is smaller. D2 uses the better result.
- The second fit counts only when the edge is round, because a room has many soft shadows.

No setting, no data format and no default changes. A frame with a sharp edge has the same result as before.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `detection`: new requirement FR-DET-021.

## Impact

`crates/oosst-core/src/vision/d2.rs`, `reduced.rs`, `docs/design/08-vision-pipeline.md` §4.2.

- **Time:** 0.2 ms more for a frame with a soft edge (radius 120 and 170 px, development computer). No change for a sharp edge.
- **Wrong objects:** in 240 synthetic images of rooms without a target, but with soft and sharp dark ellipses that are nearly circles, the search accepted an object in 80 images. Before, it was 53 with 1280×720 and 90 with the same rooms at 640×360. With a locked scale, the station accepts only an object with a radius near the radius of the target.
