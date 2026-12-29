# The search selects the target, not another round object

## Why

A user reported false detections in a dim room: the search takes other objects and misses the disc of the target. The earlier tests had only rectangular objects. A measurement with round dark objects shows the defect.

Each row has 40 synthetic frames of 1920×1080 with the target, 8 round dark objects and noise σ 8. The objects have an axis ratio of 0.75 to 1. The camera tilt is 5°. The numbers are the frames where the first result is not the disc:

| Scene | No calibration: before | No calibration: now | Calibrated: before | Calibrated: now |
|---|---|---|---|---|
| Wall darker than the paper | 0 | 0 | 0 | 0 |
| Wall as bright as the paper | 25 | 0 | 3 | 0 |
| The same, objects as large as the disc | 23 | 0 | 15 | 0 |
| Wall brighter than the paper | 40 | 9 | 7 | 3 |
| Dim target, objects darker than the disc | 17 | 8 | 2 | 4 |

The same scenes at 640×360:

| Scene | No calibration: before | No calibration: now | Calibrated: before | Calibrated: now |
|---|---|---|---|---|
| Wall darker than the paper | 0 | 0 | 0 | 0 |
| Wall as bright as the paper | 25 | 0 | 5 | 0 |
| The same, objects as large as the disc | 23 | 0 | 14 | 0 |
| Wall brighter than the paper | 40 | 6 | 36 | 1 |
| Dim target, objects darker than the disc | 38 | 12 | 17 | 3 |

There are three causes:

1. The confirmed discs were in the order of the confidence of D2. This confidence is near 1 for each clean edge, also for a weak shadow with an elliptical shape.
2. The global threshold can lie between the paper and a brighter wall. The paper card and its disc are then one dark object, and the disc is not found.
3. The first result can be one that the tracker refuses, for example because of its radius. The tracker did not look at the second result.

## What Changes

- The search orders the possible discs by their look: the axis ratio and the contrast in the reduced image. The axis ratio has the larger weight.
- The search uses a second global threshold for the darker class.
- A result that the gates of the tracker refuse comes after each result that they accept.

- Small frames, for example 640×480, use the same search. The detector searched them directly, and it kept only one disc before the selection.
- The noise filter (FR-DET-016) also filters the reduced image.

No setting, no data format and no default changes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `detection`: new requirement FR-DET-018. The text of FR-DET-015 for small frames changes in the open change `full-frame-search`.

## Impact

`crates/oosst-core/src/vision/` (`search.rs`, `select.rs`, `d1/mod.rs`, `types.rs`), `docs/design/08-vision-pipeline.md` §3. The debug data of D1 has the new optional field `axis_ratio`.
