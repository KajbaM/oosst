# Detection in very dim light

## Why

A user reported that the station misses the target in a room with little light. A measurement with synthetic frames shows a clear limit: with a paper level of 20 (of 255), the station accepted almost no frame, also with a noise σ of only 1 level. With the paper level 28, about 70 % of the frames were lost.

There are two causes:

1. D2 needs an edge gradient of at least 4 levels/px. In very dim light, the complete contrast of the disc is 10 to 20 levels, so a soft edge is flatter than this limit.
2. The automatic noise filter starts at a fixed noise level. In dim light, less noise is sufficient to break the edge.

## What Changes

- When the result of D2 is weak, D2 fits again with a limit that follows the contrast of the disc. It uses the better result. This needs a contrast that is clearly larger than the noise.
- The automatic noise filter uses the light filter earlier in dim light.

No setting, no data format and no default changes. `d2.min_gradient` stays the limit in normal light.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `detection`: new requirement FR-DET-020.

## Impact

`crates/oosst-core/src/vision/d2.rs`, `denoise.rs`, `docs/design/08-vision-pipeline.md` §4.2 and §4.4.
