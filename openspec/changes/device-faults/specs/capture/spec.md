## MODIFIED Requirements

### Requirement: FR-CAP-001 Camera list and selection by a stable id
The station SHALL list each UVC camera with its name, USB vendor:product, serial number, USB port, interface index and link speed. It SHALL select a camera by a stable id that does not use the device node number. It SHALL find the stored camera again by vendor:product and serial number, or by port when the camera has no serial number. It SHALL not guess between two equal cameras.

Priority: M (Must) · Milestone: M6 · Ref: 14 §8 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station reads a test sysfs tree with the camera node `video0` of serial number `SN0001` on port 3-2 (`crates/oosst-station/src/camera/sysfs.rs`)
- **THEN** the identity is the name "WN Camera: WN Camera", the USB id `1bcf:2c99`, the serial `SN0001`, the port `3-2`, interface 0 and the link speed 480 Mbit/s, `video1` has interface 1, and a missing node gives an empty identity without a speed

#### Scenario: Stable id without a by-id alias
- **WHEN** the node `video4` has no by-id alias (`crates/oosst-station/src/camera/nodes.rs`)
- **THEN** its id is `usb-1bcf_2c99-SN_1-index0` with the serial "SN 1", `usb-1bcf_2c99-3-2.1-index1` without a serial on port 3-2.1, and `video4` without a USB identity, and the ids `../video0` and the empty id are refused

#### Scenario: Stored camera is found again
- **WHEN** the core matches a stored identity against the connected cameras (`crates/oosst-core/src/devices/identity.rs`)
- **THEN** the serial `SN1` finds the camera on port 1-4 and not the `SN2` camera on port 3-1, another vendor:product never matches, upper-case ids match, without a serial the port 3-2 selects the camera, two equal cameras on new ports are `Ambiguous` and not selected, the metadata node (interface 1) is excluded, and a non-USB device matches by name

#### Scenario: The saved camera is unplugged
- **WHEN** the user opens Settings → Camera while the saved camera is not connected and another camera is connected (`web/e2e/calibrationProfiles.spec.ts`)
- **THEN** the page shows the saved camera as "not connected" and does not change the stored selection, and the user can select the other camera

#### Scenario: The station refuses a camera
- **WHEN** the user selects another camera and the station refuses it (`web/e2e/calibrationProfiles.spec.ts`)
- **THEN** the page shows the error and the former camera

#### Scenario: Cameras that answer late
- **WHEN** the Camera page opens and the camera list needs some seconds (`web/src/lateAnswers.test.tsx`)
- **THEN** the camera field shows "Loading cameras...", and the targets, the stored camera and the stored scale show at once

#### Scenario: Processors of a board
- **WHEN** the station reads the V4L2 nodes of a Raspberry Pi, with the drivers `bcm2835-isp`, `bcm2835-codec`, `pispbe` and `rpi-hevc-dec` (`crates/oosst-station/src/camera/sysfs.rs`)
- **THEN** the camera list does not have these nodes, and it has the USB camera and a node without a driver link

#### Scenario: Metadata node of a camera
- **WHEN** the UVC driver makes the node `video1` for the metadata beside the camera node `video0` (`crates/oosst-station/src/camera/v4l2.rs`)
- **THEN** the camera list has `video0` only, and a node with multi-planar capture stays in the list with the reason why the station cannot use it

#### Scenario: Camera list that the system does not give
- **WHEN** the system gives an error for the camera list
- **THEN** `GET /api/v1/devices/cameras` gives 503 with the reason, and the Camera page shows the reason, not an empty list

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

#### Scenario: Stream list and wizard with a fallback mode
- **WHEN** the camera has the saved mode MJPG at 60 fps and runs in the fallback mode YUYV at 10 fps (`crates/oosst-station/src/camera/devices.rs`)
- **THEN** the stream list of the camera source shows 10 Hz, and the device check of the wizard uses the format YUYV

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

#### Scenario: Controls that the station cannot read at the open
- **WHEN** the camera opens and the station cannot read its controls, or cannot apply a stored value again
- **THEN** the camera opens and gives pictures, and the station log has a warning with the camera, the control and the reason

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

#### Scenario: Fault of the camera pipeline
- **WHEN** the vision thread stops with a panic at frame 3, and in another run the capture thread stops with a panic (`crates/oosst-station/src/camera/capture_tests.rs`)
- **THEN** each capture ends with the error "The camera pipeline stopped after an internal error", the camera link is `lost`, and the next start of the capture processes its frames

#### Scenario: Slow open of the camera
- **WHEN** the open of the session camera takes 300 ms and gives an error (`crates/oosst-station/src/camera_opener.rs`)
- **THEN** no call of the input loop waits for it, only one open runs at a time, the loop gets the error, and the next open starts 1 s later

#### Scenario: Two cameras
- **WHEN** the open of one camera takes a long time and another camera starts (`crates/oosst-station/src/camera/capture_tests.rs`)
- **THEN** the other camera processes its frames, and no second open of the slow camera waits behind the first one

#### Scenario: Repeated fault
- **WHEN** a capture opens without an error and stops at once, again and again (`crates/oosst-station/src/camera_opener.rs`)
- **THEN** the station opens it one time each second

#### Scenario: Lost ALSA microphone
- **WHEN** a USB microphone goes away on a computer without a sound server, and each read of ALSA gives `-ENODEV` (`crates/oosst-station/src/audio/alsa_read.rs`)
- **THEN** the audio library gets an overrun, its recovery fails and its read loop ends, so the input closes, and the station opens the microphone again after its return

#### Scenario: New camera node without access rights
- **WHEN** the open of a camera node that is less than 5 s old gives "permission denied" (`crates/oosst-station/src/camera/v4l2.rs`)
- **THEN** the reason says that the system sets the access rights, and an older node gives the advice to add the user to the group `video`

#### Scenario: Fault of the audio worker
- **WHEN** the worker of the microphone stops with a panic during a session (`crates/oosst-station/src/audio_tests.rs`)
- **THEN** the microphone is `lost` with "Microphone lost: the audio worker stopped after an internal error", and the station opens it again

#### Scenario: Change of the selected camera
- **WHEN** the selected camera is connected and the user selects another camera, also while a preview of the other camera runs (`crates/oosst-station/src/camera/capture_tests.rs`)
- **THEN** the camera link shows the camera that is selected now, and the end of the capture of the former camera shows no loss
