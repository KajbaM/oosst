## MODIFIED Requirements

### Requirement: FR-CAP-003 Mid-exposure frame timestamps and drop detection
The station SHALL time each frame at mid-exposure on the session clock from the driver timestamp and the exposure time. It SHALL use the arrival time without a usable driver timestamp, and the uncorrected driver time without the exposure time, and SHALL flag and count both. It SHALL count sequence gaps as drops, repair non-monotonic times, and never block the driver queue.

Priority: M (Must) · Milestone: M6 · Ref: 08 §1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the tracker gets frames with the times and sequence numbers (0, 0), (10 000, 1), (5 000, 2), (20 000, 5), (40 000, 5) and (50 000, 6) µs (`crates/oosst-core/src/vision/tracker_tests.rs`)
- **THEN** the sample times are 0, 10 000, 20 000, 30 000, 40 000 and 50 000 µs, the third and fourth samples have the flag `TS_REPAIRED`, and the counters are 2 repaired times, 2 dropped frames and 1 sequence anomaly

#### Scenario: Frame time is the mid-exposure driver time
- **WHEN** a camera buffer carries a driver timestamp with an end-of-exposure source flag and the exposure time is 2 ms
- **THEN** the frame time on the session clock is the driver timestamp minus 1 ms

#### Scenario: Missing driver timestamp is visible
- **WHEN** a camera buffer has no usable driver timestamp
- **THEN** the station uses the arrival time, sets a timestamp-fallback flag on the frame and counts the fallback in diagnostics

#### Scenario: Timestamp sources and limits
- **WHEN** the station times buffers that arrive at 104 000 µs (`crates/oosst-station/src/camera/frame_time.rs`)
- **THEN** an end stamp at 100 000 µs with 2 ms exposure gives 99 000 µs, a start stamp gives 101 000 µs, a mid-exposure stamp gives 100 000 µs, a start stamp with 20 ms exposure gives 104 000 µs, an unknown or zero exposure gives 100 000 µs with the flag, a stamp absent, unmapped, older than 1 s, later than the arrival or zero gives 104 000 µs, and the counters `timestamp_fallbacks` and `exposure_unknown` are 1 each

#### Scenario: V4L2 timestamp flags
- **WHEN** the station reads the V4L2 buffer flags (`crates/oosst-station/src/camera/frame_time.rs`)
- **THEN** a monotonic stamp with the start-of-exposure source is a start stamp, a monotonic stamp without a source flag is an end stamp, and an unknown clock, a copied stamp, a zero stamp or an unknown source gives no driver stamp

#### Scenario: Full queue drops the oldest frame
- **WHEN** the capture thread pushes 100 frames into a queue of 3 that nobody reads (`crates/oosst-station/src/camera/platform.rs`)
- **THEN** each push after the third reports a drop without a wait, and the queue holds the frames 97, 98 and 99

#### Scenario: Frame arrival latency
- **WHEN** frames with a driver timestamp arrive 4 ms and 5 ms after their frame time, and a frame without a driver timestamp arrives (`crates/oosst-station/src/camera/frame_time.rs`, `crates/oosst-station/src/perf.rs`)
- **THEN** the arrival histogram counts the two timed frames in the 0.5 ms bins 8 and 10 and not the third, and the `perf` channel sends `lat_arrival_ms` with p50 and p95 over the last 5 s

#### Scenario: Burst of the driver and a full queue
- **WHEN** the driver delivers all its buffers at once and then the next frame, before the vision thread takes a frame, for each `camera.buffer_count` from 2 to 8 (`crates/oosst-station/src/camera/platform.rs`)
- **THEN** the queue between the capture and the vision thread holds `camera.buffer_count` + 2 frames and drops no frame, and a full queue drops and counts the oldest frame

#### Scenario: Gaps of the driver
- **WHEN** a source gives frames with the sequence numbers 7, 8, 10, 11, 15, 15, 2 and 3, and another source gives 4294967294, 4294967295, 0, 1 and 3 (`crates/oosst-station/src/camera/capture_tests.rs`)
- **THEN** `driver_gaps` is 4 for the first source and 1 for the second, because a repeated number, a step back and the wrap of the counter are no gaps

#### Scenario: A vision thread that is too slow
- **WHEN** a source gives 400 frames of 1280×960 without a pause (`crates/oosst-station/src/camera/capture_tests.rs`)
- **THEN** the capture thread reads all 400 frames, `pipeline_drops` is above 0, and the processed frames plus `pipeline_drops` are 400

#### Scenario: Exposure read rate
- **WHEN** a V4L2 camera runs (`crates/oosst-station/src/camera/v4l2.rs`)
- **THEN** a separate thread reads the exposure time at most one time per second, a frame gets the last value without a wait, and a failed read gives an unknown exposure

### Requirement: FR-CAP-004 Support GREY, Y16, YUYV/UYVY, NV12/I420 and MJPEG (luma-only decode)
The station SHALL extract an 8-bit luma plane from GREY, Y16, YUYV, UYVY, NV12, I420 and MJPEG frames with the core luma rules and the row stride. Y16 SHALL shift by `camera.y16_bits` (default 10, 8 to 16) and saturate at 255. MJPEG SHALL decode to luma only. A frame with bad geometry or another format SHALL be refused.

Priority: M (Must) · Milestone: M6 · Ref: 08 §2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core extracts the luma of small frames with padded rows (`crates/oosst-core/src/vision/luma.rs`)
- **THEN** GREY 3×2 with stride 5 gives 1 to 6, Y16 at 10 bits maps 1023, 512 and 4 to 255, 128 and 1, at 12 bits to 63, 32 and 0, 7 bits is refused with `InvalidBitDepth`, YUYV and UYVY take every Y byte, NV12 and I420 use the Y plane, and a zero size, a stride below the width and a short buffer are refused

#### Scenario: Station luma equals core luma
- **WHEN** the station receives a GREY, Y16, YUYV, UYVY, NV12, I420 or MJPEG frame
- **THEN** the luma plane is identical to the plane that the core luma extractor gives for the same bytes

#### Scenario: Y16 bit depth is a setting
- **WHEN** a Y16 camera delivers sample value 4095 and the Y16 bit-depth setting is 12
- **THEN** the luma value is 255

#### Scenario: MJPEG luma decode and bad frames
- **WHEN** the station decodes an 8×8 MJPEG frame of value 64 and bad frames (`crates/oosst-station/src/camera/platform.rs`, `crates/oosst-station/src/camera/luma.rs`)
- **THEN** the 64 luma values are within 2 of 64, a wrong frame size, a cut JPEG, an RGB3 frame and a Y16 bit depth of 7 are refused, and the station reuses its luma buffer without a new allocation

#### Scenario: Colour MJPEG gives the Y plane
- **WHEN** the station decodes a YCbCr 4:2:2 MJPEG frame of a nearly grey image (`crates/oosst-station/src/camera/luma.rs`)
- **THEN** it writes only the Y plane into the reused buffer, each value is within 3 of the source luma, and a frame of another size than the selected mode is refused

#### Scenario: MJPEG decode budget
- **WHEN** a release build decodes a noisy 640×480 YCbCr 4:2:2 MJPEG frame 600 times (`crates/oosst-station/src/camera/luma.rs`, in the Nightly job)
- **THEN** the p50 of the luma decode is at most 1.5 ms

### Requirement: FR-CAP-006 Set controls live with read-back verification and per-control debounce
The station SHALL check a control value against the type, range, step, menu items and bitmask of the control, and SHALL refuse a write to a read-only or inactive control. It SHALL write the value and return the read-back value. The UI SHALL debounce the changes of each control on its own and SHALL show a read-back value that differs from the request.

Priority: M (Must) · Milestone: M6 · Ref: 13 §7.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station checks values for controls (`crates/oosst-station/src/camera/controls.rs`)
- **THEN** 10 is accepted and 11 (step 5), 300 (range 0 to 255) and "x" are refused for an integer, true and 0 are accepted for a boolean, 3 is accepted and 2 is refused for a menu with the items 1 and 3, 4 is accepted and 2 is refused for the bitmask 0b101, a button press needs no value, and a read-only or `unsupported` control refuses every value

#### Scenario: Live write with read-back
- **WHEN** the user changes each control type of the simulated camera on the Camera setup page (`web/e2e/devices.spec.ts`, E2E-08; `crates/oosst-station/src/sim/controls.rs`)
- **THEN** the device reads back Brightness 200, Auto Exposure 1, exposure 20, Dynamic Framerate true, Power Line Frequency 2, Link Frequency 1 and the bitmask 4 and then 5, the bitmask 8 and an unknown control id are refused, and "Restore Defaults" sets Brightness to 128 on the device and in the page

#### Scenario: Debounce and mismatch mark
- **WHEN** the user sets Brightness to 141, 143 and 145 at once and changes another control, and the camera keeps 144 (`web/e2e/devices.spec.ts`)
- **THEN** the page writes only 145, not before 180 ms, the other control has its own write, the field shows 144 with the amber text "The camera kept 144 instead of 145", and the next value that the camera keeps removes the text

### Requirement: FR-CAP-007 Persist control values in the equipment profile
The station SHALL store the camera control values in the current equipment profile, and SHALL not store buttons. On every camera (re)open and at session start it SHALL apply the stored values of the current profile in a defined order: automatic-mode controls first, then the other controls, each group in id order. A control change SHALL go into the current profile only.

Priority: M (Must) · Milestone: M6 · Ref: 16 §4.7 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** Brightness 200, Auto Exposure 1 and exposure 20 are set on the simulated camera, "Restore Defaults" is pressed, and the device then loses its values (`crates/oosst-station/src/camera/devices.rs`)
- **THEN** the button is not stored, Brightness reads 128 after the loss, and the re-apply gives no error with Brightness 200 and an active exposure of 20

#### Scenario: Control values are scoped to equipment
- **WHEN** two equipment profiles use the same camera with different exposure values
- **THEN** opening a session with each profile applies that profile exposure value in the defined order

#### Scenario: Defined order
- **WHEN** the stored values are "Exposure Time, Absolute" (id 10), "Auto Exposure" (id 20) and "Brightness" (id 30) (`crates/oosst-station/src/camera/controls.rs`)
- **THEN** the station applies them in the order 20, 10, 30

#### Scenario: Profiles over REST
- **WHEN** the profiles A (exposure 20) and B (exposure 50) use the simulated camera with Auto Exposure 1, and a session starts with each (`crates/oosst-station/tests/equipment_api.rs`)
- **THEN** the camera exposure is 50 with B and 20 with A, a change of the current profile during the session gives 409, and the per-camera value `{"10094850": 120}` of an older settings file becomes the camera part of the default profile

#### Scenario: Values return after a reconnect
- **WHEN** Brightness is 200 and the simulated camera disconnects for 3 s during a session (`crates/oosst-station/tests/device_recovery.rs`)
- **THEN** Brightness is 200 again after the station opens the camera again

#### Scenario: Re-apply can be switched off
- **WHEN** `camera.reapply_on_open` is false, the stored brightness is 200, and the simulated camera loses power and opens again (`crates/oosst-station/tests/device_recovery.rs`)
- **THEN** the camera keeps the value of the device (not 200), and the stored value stays stored

#### Scenario: A re-applied value that the camera does not keep
- **WHEN** the station applies the stored value 200 again and the camera reads back 192 (`crates/oosst-station/src/camera/controls.rs`)
- **THEN** the control has the re-apply error "The camera reads back 192 instead of 200" on each platform, and an equal value or `true` for a stored 1 gives no error

### Requirement: FR-CAP-008 Detect camera and microphone disconnects within 1 s
The station SHALL detect the loss of the camera or the microphone within 1 s of the last data, also when the microphone stops without an error (500 ms watchdog). It SHALL show the loss with its reason in the diagnostics and in a banner, open the device again by itself, apply the stored camera controls again and keep the session running. A renumbered camera node SHALL keep its stored id.

Priority: M (Must) · Milestone: M6 · Ref: 14 §10 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the simulated camera and then the simulated microphone disconnect for 3 s during a camera session, and then the audio stops for 2 s (`crates/oosst-station/tests/device_recovery.rs`)
- **THEN** each loss has `last_detection_ms` ≤ 1000 and shows within 1.5 s with an error that contains "disconnected", each device returns to `connected` with 1 recovery, the stall is lost after 500 to 1000 ms with "Microphone lost: no audio for 500 ms", and the session stays `running`

#### Scenario: Loss banners
- **WHEN** the diagnostics show a lost camera with 2 retries and a lost microphone (`web/src/deviceBanners.test.ts`)
- **THEN** the banner is "Camera lost: Camera disconnected: the device node is gone. Reconnecting (attempt 3)… Pause the session if this takes long.", the microphone banner is "Microphone lost: no audio for 500 ms. Reconnecting… No shots are detected.", and connected devices show no banner

#### Scenario: Live page recovers
- **WHEN** the simulator disconnects the microphone for 5 s, or the camera for 6 s, during a session (`web/e2e/devices.spec.ts`; `web/e2e/live.spec.ts`, E2E-13)
- **THEN** the banner "Microphone lost" with "Reconnecting", or "Camera lost", shows and then hides, the microphone has 1 recovery with `last_detection_ms` ≤ 1000, new shots come after the camera recovery, and the session stays running

#### Scenario: Renumbered camera node
- **WHEN** the stored camera `video0` with serial `SN1` comes back as `video2` (`crates/oosst-station/src/camera/nodes.rs`)
- **THEN** `video2` gets the id `video0`, its metadata node keeps its own id, a camera with another serial keeps its id, and two equal cameras without a serial keep their ids

#### Scenario: Paused session
- **WHEN** the session is paused, the station has stopped the session capture (`running: false`, link `idle`) and the processed frame count does not change (`web/src/deviceBanners.test.ts`)
- **THEN** the Live page shows no camera banner, and a lost camera or a lost microphone still shows its loss banner

#### Scenario: Retry each second
- **WHEN** the simulated camera is away for 3 s during a session (`crates/oosst-station/tests/device_recovery.rs`)
- **THEN** the station tries to open it again one time each second until it is back

### Requirement: FR-CAP-010 Capture audio with per-period host timestamps
The station SHALL stamp each audio period with the host time and SHALL map sample indices to the session clock with a robust fit t(n) = a + b·n over the last 10 s, without pairs more than 2 ms from the line. It SHALL use the nominal rate until the fit spans 0.5 s, restart the fit after a host clock jump, and expose the RMS residual and the drift.

Priority: M (Must) · Milestone: M6 · Ref: 09 §2.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** 2400 periods of 256 samples at 44 100 Hz and 48 000 Hz have a 50 ppm crystal error, ±1 ms jitter and a 30 ms stall every 100 periods (`crates/oosst-core/src/audio/clock.rs`)
- **THEN** the residual is below 650 µs, at least 10 pairs are outliers, the drift is 50 ± 20 ppm, and the mapped time of the last period is within 100 µs of the true time

#### Scenario: Nominal rate before 0.5 s
- **WHEN** the clock at 48 000 Hz has one pair (0, 5000 µs) (`crates/oosst-core/src/audio/clock.rs`)
- **THEN** sample 48 maps to 6000 µs, no drift and no residual are reported, a non-increasing index is ignored, and the rate 0 is refused

#### Scenario: Host clock jump
- **WHEN** the host clock jumps by 5 s after 500 periods of 10 ms (`crates/oosst-core/src/audio/clock.rs`)
- **THEN** the fit restarts once and follows the new clock, after 2000 more periods the window holds at most 1001 pairs without outliers, and a reset clears the mapping

#### Scenario: Station maps onsets with the clock model
- **WHEN** the audio worker gets periods stamped 2 ms late with ±0.3 ms jitter (`crates/oosst-station/src/audio_tests.rs`)
- **THEN** sample 48 000 maps to 1 002 000 µs within 50 µs, and the published residual is below 400 µs

#### Scenario: Stereo input to one channel
- **WHEN** a stereo input has a louder right channel, and `audio.channel_mode` is `max` or `mix` (`crates/oosst-core/src/audio/channels.rs`, `RELEASING.md`)
- **THEN** `max` uses the right channel after the first 0.1 s block and follows the higher RMS of the last 2 s; `mix` uses the mean; a mono input passes unchanged; the audio status shows the input channels, the mode and the selected channel

#### Scenario: Residual limit
- **WHEN** the host times of the audio periods have a uniform jitter of ±0.4 ms, ±0.8 ms and ±1 ms (`crates/oosst-core/src/audio/clock.rs`)
- **THEN** the residual is the RMS value of the jitter within 5 % (231, 462 and 577 µs), so the first two are within the 0.5 ms limit of docs/09 §2.1 and the third is not

### Requirement: FR-CAP-012 Warning for a low delivered frame rate
The station SHALL measure the delivered frame rate over a 2 s window, reported once the window spans 1 s. It SHALL show a banner with both rates and advice when the rate is below `ui.footer.fps_warn_pct` (default 95 %) or above `200 - ui.footer.fps_warn_pct` % (default 105 %) of the requested rate, and SHALL clear the banner when the rate recovers.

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
