## Why

The camera list of a station on a Raspberry Pi has 14 nodes of the video and image processors of the board. Four of them (`bcm2835-isp-capture0` and `-capture1`) show as available cameras. A user selected one of them, and the readiness check said that the camera is ready.

## What Changes

- The camera list does not have the nodes of the image and video processors of a board.
- A stored selection of such a node shows as "not connected", so the user can select the camera.

## Capabilities

### Modified Capabilities
- `capture`: FR-CAP-001 has the scenario "Processors of a board".

## Impact

`camera/sysfs.rs` and `camera/nodes.rs` (Linux only).
