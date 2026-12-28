## ADDED Requirements

### Requirement: FR-CAP-013 Warning for damaged camera frames
The station SHALL measure the part of the camera frames that it refuses as damaged (FR-CAP-004) in each 5 s. The UI SHALL show a banner with this part and advice from 5 % until a result below 2 %. The diagnostics and the log SHALL have the reason of the last damaged frame. The log SHALL have one line for the first damaged frames and one for each change of the warning, not one for each frame.

Priority: M (Must) · Milestone: - · Ref: 08 §2

#### Scenario: Limits of the warning
- **WHEN** 100 fps have 4 %, 25 %, 3 % and 1 % damaged frames for 10 s each (`crates/oosst-core/src/devices/damage.rs`)
- **THEN** the warning starts with the first result of 25 %, stays at 3 % and ends at 1 %

#### Scenario: Reason in the diagnostics
- **WHEN** each tenth frame of 5 s lost image data (`crates/oosst-station/src/camera/damage_log.rs`)
- **THEN** `camera.performance.damage` has 500 frames, 50 damaged frames, the warning and the reason "the image data is not complete"

#### Scenario: Banner text
- **WHEN** the diagnostics show 27 % damaged frames with the warning (`web/src/deviceBanners.test.ts`)
- **THEN** the banner is "27 % of the camera frames arrive damaged, so the trace has gaps. Use a different USB cable or a USB port on the computer without a hub, or select a lower frame rate on the Camera page of Settings."
