## 1. USB link speed on Windows

- [x] 1.1 Write the tests first: the USB device of a camera link (`fr_cap_002_usb_device_of_a_camera_link`) and the speed of a hub port from `USB_DEVICE_SPEED` and the V2 flags (`fr_cap_002_usb_speed_from_the_hub_port`). Then implement `usb_device_instance` and `usb_speed_mbps`. Verify: `cargo test -p oosst-station`.
- [x] 1.2 Read the port number and ask the parent hub for the port speed (`windows_device_tree::usb_port_speed`); put the speed into the camera list and the modes report. Verify: Windows clippy (`x86_64-pc-windows-gnu`).
- [x] 1.3 Check the USB camera `32e6:9221` in the Windows 10 and Windows 11 VMs. Verify: `usb_speed_mbps` is 480 and the modes have a bandwidth level.
  - Result (2026-12-09): both VMs give `usb_speed_mbps` 480 and the budget 24.58 MB/s. NV12 640×480 at 100 fps (46.08 MB/s) is `insufficient` and suggests MJPG 640×480 at 100 fps.
- [x] 1.4 Add the Windows source of the speed to docs/21 Q-CAP-2. Verify: `openspec validate --all --strict`.
