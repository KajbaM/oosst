# Tasks

## 1. Fix

- [x] 1.1 Write the test first: a fake device that behaves like the UVC driver (each format call sets the default interval) keeps the selected interval after two opens, and a refused interval gives an error that names the frame rate. Verify: `fr_cap_002_each_open_keeps_the_selected_frame_interval` and `fr_cap_002_interval_errors_name_the_frame_rate` pass.
- [x] 1.2 Add `apply_mode` (format, then interval) in `camera/v4l2_mode.rs` and use it in `set_mode`, `preview_frame` and `open_source`. The pipeline takes its frame period from the applied interval and logs a different interval. Verify: `cargo xtask ci` passes.

## 2. Hardware check

- [x] 2.1 On the Raspberry Pi 4 with the USB 3 camera (1bcf:0b31), select MJPG 1280×720 at 60 fps and open the preview. Verify: `rate.requested_fps` and `capture_fps` of `GET /api/v1/devices/cameras/{id}/performance` are about 60.
  - Result (2026-12-20): with 0.8.6 the driver ran at 120 fps for the saved 60 fps (`rate.delivered_fps` 120.0). With the fix, the driver interval, `rate.requested_fps` and `rate.delivered_fps` were 60/60.0/59.97, 30/30.0/30.05 and 120/120.0/120.19 for MJPG 1280×720.

## 3. Close

- [ ] 3.1 Archive the change, then delete its archive folder.
