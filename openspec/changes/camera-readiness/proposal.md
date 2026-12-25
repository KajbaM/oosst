## Why

The top bar shows "Ready" while the selected camera is not connected. Without a session no capture runs, so no capture finds the loss, and the readiness looked only at the capture. The shooter saw the problem only after the start of the session. The station knows it before: the device watcher checks each 500 ms that the camera is present. The microphone item uses this check already.

## What Changes

- The camera item of the readiness is `fail` when the selected camera is not present, also when no capture runs. The item has the new field `present`.
- Its line tells the user to connect the camera again. The start guide and the New session dialog use the same item.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-usability`: NFR-USA-005, a scenario for a camera that is not connected before a session.

## Impact

- `oosst-station`: `readiness_api.rs`. Web: `readiness.ts`. `GET /api/v1/readiness` has one more field.
