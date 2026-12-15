## ADDED Requirements

### Requirement: NFR-PERF-010 Raspberry Pi 4 frame rates
On a Raspberry Pi 4 (4 GB, with a fan), the station SHALL process 640×480 frames at 60 fps in each supported format, and at 100 fps in GREY and YUYV, without pipeline drops, with audio on and 2 connected clients. 250 fps is not a target on the Raspberry Pi.

Priority: S (Should) · Milestone: - · Ref: 08 §9, 19 §2.7 · Origin: project owner request, 2026-12-15

#### Scenario: 30 min soak on a Raspberry Pi 4
- **WHEN** the soak test (`crates/oosst-station/tests/soak.rs`) runs for 30 min on a Raspberry Pi 4 at 100 fps YUYV and at 60 fps MJPEG
- **THEN** each run has 0 pipeline drops, and the memory and latency checks of the soak test pass

#### Scenario: Too slow for the selected mode
- **WHEN** the pipeline cannot keep the selected frame rate
- **THEN** the station counts and shows the drops (A10), and the readiness checklist names a lower frame rate or a mode without decode
