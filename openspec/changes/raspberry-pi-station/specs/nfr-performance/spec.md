## ADDED Requirements

### Requirement: NFR-PERF-010 Raspberry Pi 4 frame rates
On a Raspberry Pi 4 (4 GB, with a fan), the station SHALL process 640×480 frames at 60 fps in each supported format, and at 100 fps in GREY and YUYV, without pipeline drops, with audio on and 2 connected clients. 250 fps is not a target on the Raspberry Pi.

Priority: S (Should) · Milestone: - · Ref: 08 §9, 19 §2.7 · Origin: project owner request, 2026-12-15

#### Scenario: 30 min real-camera soak on a Raspberry Pi 4
- **WHEN** the real-camera soak (`nfr_perf_010_real_camera_soak_has_no_pipeline_drops` in `crates/oosst-station/tests/soak.rs`) runs for 30 min on a Raspberry Pi 4 with a USB camera and a target in view, at 640×480 MJPEG 60 fps and at 640×480 YUYV at 100 fps or the next higher rate of the camera
- **THEN** each run has 0 pipeline drops, the camera rate is not low, and the memory and latency checks of the soak test pass

#### Scenario: 30 min simulated soak on a Raspberry Pi 4
- **WHEN** the soak test with the frame loop of the simulated camera (`soak-frame-loop`) runs for 30 min on a Raspberry Pi 4 at 60 fps MJPEG
- **THEN** the run has 0 pipeline drops, and the memory and latency checks of the soak test pass

#### Scenario: Too slow for the selected mode
- **WHEN** the pipeline cannot keep the selected frame rate
- **THEN** the station counts and shows the drops (A10), and the readiness checklist names a lower frame rate or a mode without decode
