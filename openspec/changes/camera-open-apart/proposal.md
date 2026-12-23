# Proposal: camera-open-apart

## Why

The input loop reads the sound envelope and decides the shots each 5 ms. It also waited for the open of the camera. A USB camera that answers slowly can take 5 s, and the loop waited again at each try. In this time the station did not decide a shot, and it did not send the envelope and the snippets to the session.

## What Changes

- The open of the session camera runs apart from the input loop. The loop reads its result when it is there.
- One open runs at a time for a camera. After an error, the next try comes after 1 s, as before.
- Another camera does not wait for the former one and does not get its error. Each camera has its own start lock.
- When an open takes more than 5 s, the station shows the loss and does not start a second open behind the first one.
- A capture that opens and then stops at once is opened one time each second, not at each step of the loop.

## Capabilities

### Modified Capabilities

- `capture`: FR-CAP-008.

## Impact

- New file `crates/oosst-station/src/camera_opener.rs`; `crates/oosst-station/src/main.rs`: `run_inputs`; `crates/oosst-station/src/camera.rs` and `camera/platform.rs`: the start lock.
- No change to the protocol or the database.
