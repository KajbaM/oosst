## Why

The first use of a USB camera on a Raspberry Pi (2026-12-25) showed three confusing entries on the Camera page:

- The camera name was "WN Camera VGA: WN Camera VGA · usb-icSpring_WN_Camera_VGA_…". The UVC driver of Linux repeats the product name, and the page added the long id.
- The resolution list had 640 × 480 two times. Many UVC cameras list their default size first and then again in the list of all sizes.
- The frame rate list had 100 fps two times.

## What Changes

- The camera list shows a repeated name one time. The id is beside the name only when two cameras have the same name. The line below the list still shows the path, the serial number and the port.
- The mode list has each size and each frame rate one time.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `capture`: FR-CAP-001, the name in the camera list. FR-CAP-002, repeated sizes and frame rates.

## Impact

- `oosst-core`: `devices/identity.rs`. `oosst-station`: `camera/v4l2.rs`, `camera/mode_choice.rs`, `camera/devices.rs`. `web/`: `CameraSettings.tsx`.
- The stored identity of a camera and the match of its microphone do not change.
