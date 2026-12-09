## Why

FR-CAP-002 asks for the USB bandwidth estimate of each mode against the budget of the USB link speed. On Windows the camera adapter did not know the link speed (`usb_speed_mbps` null), so each mode had the level `unknown` and no lower mode was suggested. The Windows 10 and Windows 11 VMs showed this with the USB camera `32e6:9221` on 2026-12-09.

## What Changes

- The Windows camera adapter finds the USB device of the camera (the device of the link, or the parent USB device of a composite camera) and its port number on the parent hub (`CM_DRP_ADDRESS`).
- It asks the hub for the port speed: `IOCTL_USB_GET_NODE_CONNECTION_INFORMATION_EX`, and `IOCTL_USB_GET_NODE_CONNECTION_INFORMATION_EX_V2` for SuperSpeed and SuperSpeedPlus. The speed goes into the camera list and the modes report, as on Linux.
- When a step fails, the speed stays unknown, as before.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. FR-CAP-002 does not change; docs/21 Q-CAP-2 gets the Windows source of the speed.

## Impact

- `crates/oosst-station/src/camera/mf_model.rs`: `usb_device_instance`, `usb_speed_mbps` (pure, Linux tests).
- `crates/oosst-station/src/windows_device_tree.rs`: `interface_list`, `usb_port_speed`.
- `crates/oosst-station/src/camera/media_foundation/`: the camera list and the modes report.
- `crates/oosst-station/Cargo.toml`: `windows` features `Win32_Devices_Usb`, `Win32_Security`, `Win32_Storage_FileSystem`, `Win32_System_IO`.
