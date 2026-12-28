# Radius limits of the user for the target search

## Why

A user tested the tracking in a room with many dark objects. The tracker found wrong objects and missed the target. The user asked for a minimum and a maximum radius, in px or in % of the image width.

The settings `d1.r_min_pct` and `d1.r_max_pct` exist, but a calibrated scale replaces them with its radius ±25 %. A wrong calibration thus hides the target, and the user cannot correct it with the limits. The fields are also in the closed part "Advanced parameters".

## What Changes

- New setting `d1.radius_limits`: `auto` (default, as before) or `manual`. With `manual`, the search uses only the limits of the user.
- The form "Target search" on the Detection page has the setting and the two limits.
- A length in the image can be entered in px or in % of the image width. The station stores the %.
- The camera preview shows the two limits as dashed circles.
- A note shows when the calibrated radius is outside the limits.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `detection`: new requirement FR-DET-017.

## Impact

`crates/oosst-core/src/vision/` (`d1/mod.rs`, `d3.rs`, `search.rs`, `tracker_io.rs`), `settings/detection.rs`, `crates/oosst-wasm`, `web/src/`, docs/08 §4.1, §4.3 and §11, docs/13 §1.1 and §7.4, appendix A, user guide. A stored settings file stays valid: the new key has its default.
