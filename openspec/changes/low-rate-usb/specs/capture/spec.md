## MODIFIED Requirements

### Requirement: FR-CAP-012 Warning for a low delivered frame rate
The station SHALL measure the delivered frame rate over a 2 s window, reported once the window spans 1 s. It SHALL show a banner with both rates and advice when the rate is below `ui.footer.fps_warn_pct` (default 95 %) or above `200 - ui.footer.fps_warn_pct` % (default 105 %) of the requested rate, and SHALL clear the banner when the rate recovers. For a mode above the USB budget, the advice SHALL name the mode.

Priority: M (Must) · Milestone: M6 · Ref: 10 §6.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core meter gets frames 33 333 µs apart, then 66 667 µs apart (`crates/oosst-core/src/devices/rate.rs`)
- **THEN** 30 frames give no rate, 300 frames give 30.0 fps and the slower frames give 15.0 fps within 0.01, a time step back starts a new window, 28 of 30 fps at 95 % is low at 93.333 %, 29 and 30.5 fps are not low, and 5000 frames 500 µs apart keep at most 2048 times and give 2000 fps within 1

#### Scenario: Rate banner text
- **WHEN** the diagnostics show 25.0 fps delivered of 50 fps requested with the flag `low` (`web/src/deviceBanners.test.ts`)
- **THEN** the warning banner is "Camera delivers 25.0 fps of the requested 50 fps. Turn off auto-exposure priority (Exposure, Dynamic Framerate) or use a shorter exposure."

#### Scenario: Auto-exposure priority halves the rate
- **WHEN** "Exposure, Dynamic Framerate" is true on the simulated camera (`crates/oosst-station/src/sim/mod.rs`, `crates/oosst-station/src/sim/controls.rs`)
- **THEN** the mode period stays 10 000 µs, the frames arrive 20 ms apart without a sequence gap, the status shows `half_rate` true, and the manual exposure mode ends the half rate

#### Scenario: Live banner shows and clears
- **WHEN** a camera session runs at 25 fps and the user sets Auto Exposure 3 and Dynamic Framerate true, then Dynamic Framerate false (`web/e2e/devices.spec.ts`)
- **THEN** a banner with "Camera delivers", "of the requested 25 fps" and "Exposure, Dynamic Framerate" shows within 15 s, and it hides within 15 s after the change back

#### Scenario: High rate warning
- **WHEN** the core compares 120 fps delivered with 60 fps requested at 95 % (`crates/oosst-core/src/devices/rate.rs`), and the diagnostics show this rate with the flag `high` (`web/src/deviceBanners.test.ts`, `web/src/readiness.test.ts`)
- **THEN** `high` is true and `low` is false, 32 of 30 fps is high, 31.5 and 30.5 of 30 fps are not high, 32 of 30 fps at 90 % is not high, the banner is "Camera delivers 120.0 fps, more than the requested 60 fps. The camera did not apply the frame rate of the mode. Select the mode again on the Camera page of Settings.", and the readiness line is "120 fps of 60 fps. The camera did not apply the frame rate of the mode. Select the mode again."

#### Scenario: Colours of the footer rates
- **WHEN** the mode has 100 fps, the limit is 95 %, and the footer gets the rates 100, 95, 94.8, 50 and 49.9 fps (`web/src/stationStatus.test.ts`)
- **THEN** the camera rate and the processing rate have the levels ok, ok, warning, warning and error

#### Scenario: Mode above the USB budget
- **WHEN** a camera opens in YUYV 640×480 at 100 fps on a 480 Mbit/s link, delivers 30 fps, and also has MJPG 640×480 at 100 fps (`crates/oosst-station/src/camera/bandwidth.rs`, `web/src/readiness.test.ts`, `web/src/deviceBanners.test.ts`)
- **THEN** the readiness line is "Only 30 of 100 fps. The USB link is too slow for YUYV 640×480 at 100 fps. Select MJPG 640×480 at 100 fps on the Camera page of Settings.", and the banner and the wizard give the same advice; a camera without a mode that fits gets the advice to select MJPG or a lower frame rate
