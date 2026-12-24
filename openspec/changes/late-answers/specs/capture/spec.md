## MODIFIED Requirements

### Requirement: FR-CAP-002 Enumerate formats, resolutions and frame rates
The station SHALL list the camera formats, resolutions and frame rates, and SHALL apply the selected mode, also to a running camera. Each mode SHALL show its bandwidth estimate (MJPEG at 0.5 byte per pixel) against the budget of the USB link, with the level `ok`, `tight`, `insufficient` or `unknown`. A mode that does not fit or a stream refused for bandwidth SHALL name a lower mode.

Priority: M (Must) · Milestone: M6 · Ref: 13 §7.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core estimates the bandwidth of camera modes (`crates/oosst-core/src/devices/bandwidth.rs`)
- **THEN** YUYV 640×480 at 30 fps is 18 432 000 B/s, GREY 640×480 at 100 fps is 30 720 000 B/s, MJPG 1280×720 at 30 fps is 13 824 000 B/s, the USB 2.0 budget is 24 576 000 B/s, the USB 1.1 budget is 1 023 000 B/s, and on a 480 Mbit/s link YUYV 640×480 at 15 fps is `ok`, YUYV 800×600 at 25 fps is `tight` and GREY 640×480 at 100 fps is `insufficient`, and an unknown link speed gives `unknown`

#### Scenario: Suggested lower mode
- **WHEN** GREY 640×480 at 100 fps does not fit a 480 Mbit/s link (`crates/oosst-core/src/devices/bandwidth.rs`)
- **THEN** the suggestion is the same resolution at the highest rate that fits: MJPG 640×480 at 100 fps when the camera has it, else GREY 640×480 at 60 fps, and no suggestion comes when the mode fits or the link speed is unknown

#### Scenario: Station mode list and bandwidth error
- **WHEN** the station annotates the modes of a GREY 640×480 camera on a 480 Mbit/s link and opens it at 100 fps (`crates/oosst-station/src/camera/bandwidth.rs`, `crates/oosst-station/src/sim/mod.rs`)
- **THEN** the list shows the budget 24.58 MB/s, the estimate 30.72 MB/s, the level `insufficient` and the suggested 50 fps, the open fails with "Not enough USB bandwidth for GREY 640×480 at 100 fps (about 30.7 MB/s needed, 24.6 MB/s available on this USB link). Select a lower mode: GREY 640×480 at 50 fps.", and the 50 fps mode opens with a frame period of 20 000 µs

#### Scenario: Mode picker applies the lower mode
- **WHEN** the Camera setup page shows the simulated GREY 160×120 camera at 100 fps on a 12 Mbit/s link (`web/e2e/devices.spec.ts`)
- **THEN** the note shows "Bandwidth about 1.9 MB/s of 1.0 MB/s (12 Mbit/s USB link)" and "not enough USB bandwidth", the button "Use GREY 160×120 at 25 fps" changes it to "Bandwidth about 0.5 MB/s", and "Apply mode" shows "Active: GREY 160×120 · 25.0 fps" and stores the interval 4/100

#### Scenario: Start mode without a saved mode
- **WHEN** a camera without a saved mode reports MJPEG 640×480 at 100 fps only and YUYV at 30 fps, with the schema defaults of `camera.*` (`crates/oosst-station/src/camera/mode_choice.rs`)
- **THEN** the station opens MJPEG 640×480 at 100 fps; with GREY present it takes GREY at its highest rate; a wanted `camera.format` that the device has wins; a camera without modes gives the error "The camera reports no capture mode"

#### Scenario: Each open keeps the selected frame rate
- **WHEN** a UVC camera with the default interval 1/120 has the saved mode MJPG 1280×720 at 60 fps, and the station opens the camera for the mode selection and again for the pipeline (`crates/oosst-station/src/camera/v4l2_mode.rs`)
- **THEN** each open sets the format and then the frame interval 1/60, the pipeline uses the interval that the driver gives back for its frame period, and a driver that refuses the interval gives an error that names the frame rate

#### Scenario: Saved mode that the camera does not have
- **WHEN** the equipment profile has the mode MJPG 640×480 at 30 fps, and the camera has only GREY 640×360 at 15 and 30 fps
- **THEN** the camera opens in its own last mode, else in the start mode, the station log has a warning with the saved mode and the used mode, and a request for MJPG on this camera is refused

#### Scenario: Fallback mode
- **WHEN** the camera has the saved mode MJPG 1280×720 at 60 fps, opens at a slower USB port without this mode, and then opens at the first port again (`crates/oosst-station/src/camera/devices.rs`, `web/src/readiness.test.ts`)
- **THEN** the saved mode stays, the camera item of the readiness list has the status `warn` and names the saved mode and the used mode, and at the first port the camera opens in the saved mode without a warning

#### Scenario: Fallback mode of a profile without a camera
- **WHEN** the active equipment profile has a mode but no camera, a known camera opens in a slower mode, and the user then unplugs the camera (`crates/oosst-station/src/camera/devices.rs`)
- **THEN** the mode of the profile stays, and the station shows no fallback mode after the camera is unplugged

#### Scenario: Mode change of a running camera
- **WHEN** two preview clients read the simulated camera at 100 fps and the user selects 50 fps, and a camera session runs at 100 fps and the user selects 25 fps (`crates/oosst-station/tests/camera_mode_change.rs`)
- **THEN** the camera delivers 50 fps and 25 fps, both preview streams stay open, the session keeps its camera, and a second selection of 50 fps does not stop the camera

#### Scenario: Mode change during a session
- **WHEN** a camera session with an open preview changes the frame rate three times, and then selects another image size (`crates/oosst-station/tests/camera_mode_change.rs`)
- **THEN** after each change the capture thread of the session opens the camera again, the preview stream stays open, and the other image size gets 400 while the camera continues

#### Scenario: Selection of the fallback mode
- **WHEN** a camera runs in a fallback mode and the user selects this mode (`crates/oosst-station/src/camera/devices.rs`)
- **THEN** the station saves the mode, the fallback warning ends, and the camera does not stop

#### Scenario: Another camera while the first one answers
- **WHEN** the user selects camera B while camera A reads its modes, changes its mode or checks the target (`web/src/lateAnswers.test.tsx`)
- **THEN** the modes and the check result of camera A go at once, the page shows "Loading camera modes..." until camera B answers, and the late answer of camera A does not change the page

### Requirement: FR-CAP-006 Set controls live with read-back verification and per-control debounce
The station SHALL check a control value against the type, range, step, menu items and bitmask of the control, and SHALL refuse a write to a read-only or inactive control. It SHALL write the value and return the read-back value. The UI SHALL debounce the changes of each control and SHALL show a read-back value that differs from the request. A late answer SHALL NOT replace newer data.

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

#### Scenario: Slow camera
- **WHEN** a camera answers after the user selected another camera, or after the user moved the same control again (`web/src/CameraControls.test.tsx`)
- **THEN** the page shows only the controls of the selected camera, a read-back of an older change does not move the control, and a change that waits for its debounce goes to its own camera at once when the user leaves
