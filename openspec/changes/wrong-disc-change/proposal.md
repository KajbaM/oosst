# The tracker changes from a wrong disc to the target

## Why

In track mode, the detectors search only the area around the present disc. When the gun comes up, the first disc in the image can be another dark object or the target of the next lane. The tracker then followed it as long as it was in the image, also when the target was at the aim point. The user saw tracking on a wrong object and no trace on the target.

`round-object-search` decreases the number of wrong first discs. It cannot help when the target is not in the image at that time.

## What Changes

- When the aim point is more than 3 disc radii from the present disc, the tracker searches the full frame every 100 ms, and again in the next frame when it finds another disc.
- It changes to another disc when two searches in a row find the same one, this disc is nearer to the aim point, it looks like the target at least 0.8 times as much as the present one, and the gates accept it.
- The trace breaks at the change. The samples for the time of a gap break are rejected with the reason `REJ_JUMP`.
- An aim on the target has no such search, so the tracker cannot leave the target then.

No setting and no data format changes. The diagnostics have two new counters.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `tracking`: new requirement FR-TRK-008.

## Impact

`crates/oosst-core/src/vision/` (`rival.rs`, `tracker.rs`, `tracker_io.rs`, `search.rs`, `types.rs`), `docs/design/08-vision-pipeline.md` §3.
