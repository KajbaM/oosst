# Focus limit that follows the size of the disc

## Why

The image-quality step and the focus bar call an image sharp when the 10–90 % edge width is below 2 px. This limit is the same for each resolution. One lens at one focus gives a wider edge in px on a camera with more pixels. So a camera with a high resolution does not pass, although its image shows more detail. With a black disc of 340 px, the limit asked for a focus that is 3.4 times finer than with a disc of 100 px. The user cannot get such an image, and the warning is false.

## What Changes

- The limit is 4 % of the disc radius, and at least 2 px. Up to a disc diameter of 100 px, the limit is the same as before.
- The wizard shows the limit that applies.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `calibration`: FR-CAL-003, limit of the edge width.

## Impact

`crates/oosst-core/src/vision/quality.rs`, `web/src/CalibrationWizard.tsx`, `docs/design/10-coordinates-and-calibration.md` §6.2. The camera performance answer has the new field `edge_width_limit_px`.
