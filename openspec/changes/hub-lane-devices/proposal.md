# Lost camera or microphone on the lane tile

## Why

When the camera of a lane stops during a relay, the station of the lane shows a banner. The tile of the hub stayed on "Connected" with an old target and a timer that counts down. The range officer did not see that this lane records no shots.

## What Changes

- The `perf` message of a station has the state of the camera and of the microphone.
- The tile of a connected lane tells that a device is lost or is not connected.

## Capabilities

### Modified Capabilities

- `hub`: new requirement FR-HUB-024.

## Impact

`crates/oosst-station/src/device_link.rs`, `perf.rs` and `audio/status.rs`; `web/src/hub/hubModel.ts` and `LaneTile.tsx`; docs/13 §5.4, docs/17 §3.8, `docs/user/use/range-hub.md`. The `perf` message gets one more field. An older station does not send it, and its tile then shows no device text.
