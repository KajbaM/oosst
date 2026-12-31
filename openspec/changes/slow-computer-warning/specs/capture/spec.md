## ADDED Requirements

### Requirement: FR-CAP-016 Warning for a computer that is too slow
The station SHALL measure the part of the camera frames that it drops because the image processing is too slow, in each 5 s with a calibrated scale. The UI SHALL show a banner with this part and advice from 5 % until a result below 2 %. The log SHALL have one line for each change of the warning. The advice SHALL name the mode of the same format and size with the highest rate up to 90 % of the processed rate, if there is one.

Priority: M (Must) · Milestone: - · Ref: 08 §1

#### Scenario: Limits of the warning
- **WHEN** 40 % of the frames of 5 s are dropped, and then no frame of the next 5 s (`crates/oosst-station/src/camera/capture_tests.rs`)
- **THEN** `camera.performance.overload` has 500 frames, 200 dropped frames and the warning, and the next result ends the warning

#### Scenario: No calibrated scale
- **WHEN** each second frame of 10 s is dropped while the station has no calibrated scale for the target (`crates/oosst-station/src/camera/capture_tests.rs`)
- **THEN** `camera.performance.overload` is null and the UI shows no banner

#### Scenario: Banner text
- **WHEN** the diagnostics show 39 % dropped frames with the warning (`web/src/deviceBanners.test.ts`)
- **THEN** the banner is "This computer is too slow for the camera mode: it does not process 39 % of the frames. Select a lower frame rate or a smaller image on the Camera page of Settings, or close other programs."
- **AND** a paused session shows no such banner

#### Scenario: A mode that fits
- **WHEN** a computer processes 61 frames per second of a camera at 640×480 and 100 fps, and the camera also has 60, 50 and 30 fps (`crates/oosst-core/src/devices/bandwidth.rs`)
- **THEN** the suggested mode is 640×480 at 50 fps in the same format, so the calibration stays valid
- **AND** the banner names this mode in place of "a lower frame rate or a smaller image" (`web/src/deviceBanners.test.ts`)
