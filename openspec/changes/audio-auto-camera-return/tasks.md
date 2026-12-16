# Tasks

## 1. Reopen the camera microphone

- [x] 1.1 Write the test first: `fr_cap_009_auto_reopens_when_the_camera_microphone_returns`. Then add `auto_reopens` to the core, and apply it in the microphone presence check of the station. Verify: `cargo xtask ci` passes.
- [x] 1.2 Check it with the WN Camera: start the capture with no camera selected, then select the camera. The capture opens "WN Camera Analog Stereo" within 1 s (done 2026-12-16).

## 2. Close

- [ ] 2.1 Archive the change, then delete its archive folder.
