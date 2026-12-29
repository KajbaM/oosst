# The shot decision waits for a late sample

## Why

The change `late-samples` (FR-TRK-007) corrected the trace for a camera with large frames, where a sample can come 60 ms or more after its frame. The shot decision still has its former timeout: about 75 ms after the shot at 100 fps. When the pipeline is slower than this, the station decides before the sample of the frame after the shot is there. The shot then gets the position of a frame before the shot, or no position, although the camera saw the target.

## What Changes

- When the camera already gave a frame after the shot, the timeout of the decision is 500 ms later. The first sample after the shot still decides at once.
- When the camera stopped before the shot, the timeout does not change.

No setting, no data format and no protocol message changes. A replay does not change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `shot-detection`: FR-SHOT-006.

## Impact

`crates/oosst-core/src/audio/context.rs`, `crates/oosst-station/src/shot_decision.rs`, `inputs.rs`, `docs/design/09-shot-detection-and-av-sync.md` §5.2.
