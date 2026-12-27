## Why

The station interpolates the shot position between the last frame before the shot and the next frame. The muzzle of a gun with a large recoil flips after the shot, so the next frame can show the recoil. The interpolation then moves the shot in the direction of the recoil. With the simulated muzzle flip of a pistol at 100 fps, the median error is 9 mm and one shot in ten has more than 30 mm.

The camera cannot tell recoil from a trigger jerk between the last frame and the shot. The owner asked about this on 2026-12-28. The recorded shots of an air pistol support the doubt: the rule changes 3 of 478 shots, one of them is a dry shot, and the movements do not repeat from shot to shot as recoil does. So the correction is a setting that is off by default.

## What Changes

- New setting `trace.recoil_correction`, off by default, in Settings → Trace (advanced mode).
- With the setting on: when the frame after a live shot is far from the path of the aim, the shot position is on the path of the frames before the shot.
- "Far" is more than 6 × the usual error of the path in this hold, and more than 1 nominal mm. So the normal motion of a restless hold does not count.
- A dry shot never uses the correction, because it has no recoil.
- The recompute job of a stored session and a change of the shot delay use the stored setting of the session.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `shot-detection`: shot position with recoil between two frames (FR-SHOT-016, new requirement; FR-SHOT-008).

## Impact

- Core: `geometry/recoil.rs` (new), `geometry/interpolate.rs` (`shot_position` takes the scale of the samples when the correction is on), `settings/shot.rs`.
- Station: `camera.rs`, `history/recompute.rs`, `history/delay.rs`.
- Web: one switch in the Trace settings.
- Stored data: the format does not change. The `weight` of the interpolation record can be more than 1. No stored shot changes while the setting is off.
