## Why

In the Windows 10 and Windows 11 VMs (2026-12-09) the USB camera `32e6:9221` got the id `usb-32e6_9221-6_86144e9_0_0000-index0` and the identity `serial: null`. Its microphone got the serial number `251226001`. The Media Foundation link of a composite camera (camera and microphone) has no serial number, so the station used the instance segment of the link (docs/21 Q-CAP-1). That segment changes when the user connects the camera to another USB port. On Linux the same camera gets an id with its serial number, which does not change with the port (FR-CAP-001).

## What Changes

- The Windows camera adapter reads the parents of the camera device in the device tree. The parent USB device of the same vendor and product id gives the serial number. The id and the identity then use it, as on Linux: `usb-32e6_9221-251226001-index0`.
- The configuration manager walk moves from the WASAPI code into `windows_device_tree.rs`, for the cameras and the microphones.
- A camera without a serial number keeps the id from the instance segment.
- No migration: Windows camera support is not in a release yet. A stored id of a development build is found again through the stored identity, or the user selects the camera again.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. FR-CAP-001 does not change; docs/21 Q-CAP-1 gets the Windows rule.

## Impact

- `crates/oosst-station/src/camera/mf_model.rs`: `link_instance_id`, `device_identity`, `camera_id_in_tree` (replaces `camera_id`).
- `crates/oosst-station/src/camera/media_foundation/devices.rs`: the camera list and the presence check.
- `crates/oosst-station/src/windows_device_tree.rs` (new), `crates/oosst-station/src/audio/windows_endpoint.rs`.
- `docs/design/21-open-questions-and-assumptions.md`: Q-CAP-1.
