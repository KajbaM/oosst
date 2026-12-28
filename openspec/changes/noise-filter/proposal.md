# Noise filter for dim light

## Why

A user tested a camera with 1920×1080 at 120 fps in dim light. The image had much noise. The tracker found wrong objects and missed the target. The user asked for a filter option.

With paper 70, black 30 and a noise σ of 15 levels, the adaptive threshold accepted 2 of 24 frames in the predicted area. With paper 110 and σ 25, Otsu gave an RMS error of 0.37 px (now 0.24 px).

## What Changes

- The detectors get the search area after a symmetric filter in the image plane.
- New setting `detector.noise_filter`: `auto` (default), `off`, `light`, `strong`. `auto` measures the noise and filters only a noisy image.
- Settings → Detection has the new form "Target search" with this setting (advanced mode).

The filter uses one frame only, so it adds no delay. Images with normal noise give the same results as before, so the golden datasets do not change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `detection`: new requirement FR-DET-016.

## Impact

`crates/oosst-core/src/vision/denoise.rs`, `fusion.rs`, `settings/detection.rs`, `web/src/`, docs/08 §4.4 and §11, docs/13 §7.4, appendix A, user guide. A stored settings file stays valid: the new key has its default.
