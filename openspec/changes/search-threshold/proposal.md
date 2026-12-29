# Each searched area has its own threshold

## Why

A user reported that the station sometimes loses the target and does not find it again. One cause is the threshold of D1. D1 smooths this threshold from call to call: it moves 20 % of the difference in each call. This is correct for the frames of one disc. In a full-frame search, the calls see different areas. The threshold of a lamp or of a blank wall then went into the next area, and into track mode.

A test shows the defect: a target in bright light, then 300 ms of a bright wall without a target, then a target in dim light, at 100 frames/s. Before this change, the tracker needed 11 frames to find the dim target. Now it finds the target in the first frame.

The search also measured up to 4 possible discs in each frame, also when the first one was the target. This time is not available on a slow computer.

## What Changes

- In a search, D1 starts in each area with the threshold that found the possible disc in the reduced image. It does not store the result.
- When the tracker accepts a disc from a search, track mode starts with the threshold of this disc.
- A search for an unknown disc stops at the first disc that the gates accept. The search for a better disc (FR-TRK-008) still measures all possible discs.
- A global threshold that only divides noise is not used. The limit now increases with the measured noise.
- The card and its disc have the same centre. They were one possible disc, so the card could hide its disc on a bright wall. They are now two possible discs.

No setting, no data format and no default changes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `detection`: new requirement FR-DET-019. FR-DET-018 gets one more scenario in the open change `round-object-search`.

## Impact

`crates/oosst-core/src/vision/` (`search.rs`, `live_d1.rs`, `tracker.rs`, `types.rs`, `rival.rs`, `d1/mod.rs`), `docs/design/08-vision-pipeline.md` §3 and §4.1. The debug data of D1 has the new optional field `middle`.
