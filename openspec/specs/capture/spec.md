# Capture Specification

## Purpose
Camera and microphone capture in the station: device lists, modes, controls, frame and audio timestamps, disconnect handling and the simulated devices. Narrative: `docs/design/08-vision-pipeline.md` §1–§2, `docs/design/09-shot-detection-and-av-sync.md` §2 and `docs/design/14-system-architecture.md` §8.

## Requirements

### Requirement: FR-CAP-001 Camera list and selection by a stable id
The station SHALL list each UVC camera with its name, USB vendor:product, serial number, USB port, interface index and link speed. It SHALL select a camera by a stable id that does not use the device node number. It SHALL find the stored camera again by vendor:product and serial number, or by port when the camera has no serial number. It SHALL not guess between two equal cameras.

Priority: M (Must) · Milestone: M6 · Ref: 14 §8 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station reads a test sysfs tree with the camera node `video0` of serial number `SN0001` on port 3-2 (`crates/oosst-station/src/camera/sysfs.rs`)
- **THEN** the identity is the name "WN Camera: WN Camera", the USB id `1bcf:2c99`, the serial `SN0001`, the port `3-2`, interface 0 and the link speed 480 Mbit/s, `video1` has interface 1, and a missing node gives an empty identity without a speed

#### Scenario: Stable id without a by-id alias
- **WHEN** the node `video4` has no by-id alias (`crates/oosst-station/src/camera/nodes.rs`)
- **THEN** its id is `usb-1bcf_2c99-SN_1-index0` with the serial "SN 1", `usb-1bcf_2c99-3-2.1-index1` without a serial on port 3-2.1, and `video4` without a USB identity, and the ids `../video0` and the empty id are refused

#### Scenario: Alias with special characters
- **WHEN** udev makes an alias with the characters `#+-.:=@_`, a hexadecimal code such as `\x2f`, or characters that are not ASCII (`crates/oosst-station/src/camera/nodes.rs`)
- **THEN** the station accepts the id, and it refuses an id with a slash, a space, a quote, a percent sign or a control character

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

#### Scenario: Reads of the Camera page
- **WHEN** the user opens the Camera page with a saved camera (`web/src/viewLoads.test.tsx`)
- **THEN** the browser reads the stored camera values, the app settings and the modes one time each

#### Scenario: One read of the frame rates fails
- **WHEN** the preview runs, one read of the frame rates fails and the next one works (`web/src/viewLoads.test.tsx`)
- **THEN** the page shows the error after the first read and no error after the second read

#### Scenario: Name that the driver repeats
- **WHEN** the driver gives a camera the name "WN Camera: WN Camera", or a cut repetition as in "Integrated Camera: Integrated C" (`crates/oosst-core/src/devices/identity.rs`, `web/src/viewLoads.test.tsx`)
- **THEN** the camera list shows "WN Camera" and "Integrated Camera", the name "Camera A: Front" stays, and the list shows the id beside the name only when two cameras have the same name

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

#### Scenario: Sizes that the driver lists two times
- **WHEN** a camera lists 640×480 two times, each with 100 fps two times, as many UVC cameras do with their default size (`crates/oosst-station/src/camera/mode_choice.rs`)
- **THEN** the mode list has 640×480 one time, with 100 fps one time, and the order of the sizes does not change

#### Scenario: Mode that the Camera page shows
- **WHEN** a client reads the mode list of a camera without a saved mode, with a saved mode, with a fallback mode, and with a saved mode that the camera does not have (`crates/oosst-station/src/camera/devices.rs`)
- **THEN** `start_mode` is the start mode, the saved mode, the fallback mode, and the start mode, and the Camera page shows this mode

#### Scenario: Another format or size keeps the rest of the mode
- **WHEN** the user selects another format or size on the Camera page (`web/src/cameraModes.test.ts`)
- **THEN** the new mode keeps the size and the frame rate when the camera has them, else it has the nearest size and the highest frame rate that the USB link can move

### Requirement: FR-CAP-003 Mid-exposure frame timestamps and drop detection
The station SHALL time each frame at mid-exposure on the session clock from the driver timestamp and the exposure time. It SHALL use the arrival time without a usable driver timestamp, and the uncorrected driver time without the exposure time, and SHALL flag and count both. It SHALL count sequence gaps as drops, repair non-monotonic times, and never block the driver queue.

Priority: M (Must) · Milestone: M6 · Ref: 08 §1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the tracker gets frames with the times and sequence numbers (0, 0), (10 000, 1), (5 000, 2), (20 000, 5), (40 000, 5) and (50 000, 6) µs (`crates/oosst-core/src/vision/tracker_tests.rs`)
- **THEN** the sample times are 0, 10 000, 20 000, 30 000, 40 000 and 50 000 µs, the third and fourth samples have the flag `TS_REPAIRED`, and the counters are 2 repaired times, 2 dropped frames and 1 sequence anomaly

#### Scenario: One late time does not delay the later samples
- **WHEN** frames come each 10 ms and the time of the third frame is 25 ms too late (`fr_cap_003_one_late_time_does_not_delay_the_later_samples`)
- **THEN** the sample times increase, the next six times are repaired, and each later sample has the time of its frame

#### Scenario: Frame time is the mid-exposure driver time
- **WHEN** a camera buffer carries a driver timestamp with an end-of-exposure source flag and the exposure time is 2 ms
- **THEN** the frame time on the session clock is the driver timestamp minus 1 ms

#### Scenario: Missing driver timestamp is visible
- **WHEN** a camera buffer has no usable driver timestamp
- **THEN** the station uses the arrival time, sets a timestamp-fallback flag on the frame and counts the fallback in diagnostics

#### Scenario: A frame without a driver timestamp is not a loss on Windows
- **WHEN** the camera gives a frame each 33.3 ms and some of the frames have no driver timestamp (`crates/oosst-station/src/camera/mf_stream.rs`)
- **THEN** the station compares the arrival times of such a frame and its neighbours, and it counts no drop

#### Scenario: Timestamp sources and limits
- **WHEN** the station times buffers that arrive at 104 000 µs (`crates/oosst-station/src/camera/frame_time.rs`)
- **THEN** an end stamp at 100 000 µs with 2 ms exposure gives 99 000 µs, a start stamp gives 101 000 µs, a mid-exposure stamp gives 100 000 µs, a start stamp with 20 ms exposure gives 104 000 µs, an unknown or zero exposure gives 100 000 µs with the flag, a stamp absent, unmapped, older than 1 s, later than the arrival or zero gives 104 000 µs, and the counters `timestamp_fallbacks` and `exposure_unknown` are 1 each

#### Scenario: V4L2 timestamp flags
- **WHEN** the station reads the V4L2 buffer flags (`crates/oosst-station/src/camera/frame_time.rs`)
- **THEN** a monotonic stamp with the start-of-exposure source is a start stamp, a monotonic stamp without a source flag is an end stamp, and an unknown clock, a copied stamp, a zero stamp or an unknown source gives no driver stamp

#### Scenario: Full queue drops the oldest frame
- **WHEN** the capture thread pushes 100 frames into a queue of 3 that nobody reads (`crates/oosst-station/src/camera/platform/tests.rs`)
- **THEN** each push after the third reports a drop without a wait, and the queue holds the frames 97, 98 and 99

#### Scenario: Frame arrival latency
- **WHEN** frames with a driver timestamp arrive 4 ms and 5 ms after their frame time, and a frame without a driver timestamp arrives (`crates/oosst-station/src/camera/frame_time.rs`, `crates/oosst-station/src/perf.rs`)
- **THEN** the arrival histogram counts the two timed frames in the 0.5 ms bins 8 and 10 and not the third, and the `perf` channel sends `lat_arrival_ms` with p50 and p95 over the last 5 s

#### Scenario: Burst of the driver and a full queue
- **WHEN** the driver delivers all its buffers at once and then the next frame, before the vision thread takes a frame, for each `camera.buffer_count` from 2 to 8 (`crates/oosst-station/src/camera/platform/tests.rs`)
- **THEN** the queue between the capture and the vision thread holds `camera.buffer_count` + 2 frames and drops no frame, and a full queue drops and counts the oldest frame

#### Scenario: Gaps of the driver
- **WHEN** a source gives frames with the sequence numbers 7, 8, 10, 11, 15, 15, 2 and 3, and another source gives 4294967294, 4294967295, 0, 1 and 3 (`crates/oosst-station/src/camera/capture_tests.rs`)
- **THEN** `driver_gaps` is 4 for the first source and 1 for the second, because a repeated number, a step back and the wrap of the counter are no gaps

#### Scenario: A vision thread that is too slow
- **WHEN** a source gives 400 frames of 1280×960 without a pause (`crates/oosst-station/src/camera/capture_tests.rs`)
- **THEN** the capture thread reads all 400 frames, `pipeline_drops` is above 0, and the processed frames plus `pipeline_drops` are 400

#### Scenario: Exposure read rate
- **WHEN** a V4L2 camera runs (`crates/oosst-station/src/camera/v4l2/exposure.rs`)
- **THEN** a separate thread reads the exposure time at most one time per second, a frame gets the last value without a wait, and a failed read gives an unknown exposure

#### Scenario: Frame numbers of the station
- **WHEN** a source gives frames with the driver numbers 500, 501, 501, 0, 1, 2 and 3 (`crates/oosst-station/src/camera/capture_tests.rs`), and a new capture run starts with numbers near the last number of the former run (`crates/oosst-station/src/camera/platform/tests.rs`)
- **THEN** the history has 7 samples with the numbers 500 to 506, `driver_gaps` is 0, `driver_sequence_anomalies` is 2, and the reader gets each sample of the new run once

### Requirement: FR-CAP-004 Support GREY, Y16, YUYV/UYVY, NV12/I420 and MJPEG (luma-only decode)
The station SHALL extract an 8-bit luma plane from GREY, Y16, YUYV, UYVY, NV12, I420 and MJPEG frames with the core luma rules and the row stride. Y16 SHALL shift by `camera.y16_bits` (default 10, 8 to 16) and saturate at 255. MJPEG SHALL decode to luma only. A damaged frame, an MJPEG frame with lost data, and a frame with bad geometry or another format SHALL be refused and counted.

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
- **WHEN** the station decodes an 8×8 MJPEG frame of value 64 and bad frames (`crates/oosst-station/src/camera/platform/tests.rs`, `crates/oosst-station/src/camera/luma.rs`)
- **THEN** the 64 luma values are within 2 of 64, a wrong frame size, a cut JPEG, an RGB3 frame and a Y16 bit depth of 7 are refused, and the station reuses its luma buffer without a new allocation

#### Scenario: Colour MJPEG gives the Y plane
- **WHEN** the station decodes a YCbCr 4:2:2 MJPEG frame of a nearly grey image (`crates/oosst-station/src/camera/luma.rs`)
- **THEN** it writes only the Y plane into the reused buffer, each value is within 3 of the source luma, and a frame of another size than the selected mode is refused

#### Scenario: MJPEG decode budget
- **WHEN** a release build decodes a noisy 640×480 YCbCr 4:2:2 MJPEG frame 600 times (`crates/oosst-station/src/camera/luma.rs`, in the Nightly job)
- **THEN** the p50 of the luma decode is at most 1.5 ms

#### Scenario: One decode for each frame
- **WHEN** a complete MJPEG frame with 4:4:4, 4:2:2 or 4:2:0 sampling and an end marker arrives, with or without restart markers (`crates/oosst-codec/src/jpeg_scan_tests.rs`)
- **THEN** the first decode accepts the frame, so the station does not decode it a second time

#### Scenario: Damaged frames
- **WHEN** the driver marks 2 of 10 frames as damaged, and a 640×480 MJPEG frame is cut at 30, 60, 90 and 97 % of its data, with and without zeros after the cut (`crates/oosst-station/src/camera/capture_tests.rs`, `crates/oosst-station/src/camera/luma.rs`)
- **THEN** the station processes 8 frames and counts 2 decode errors, refuses each cut frame, also for the single frame of the setup view, and accepts a complete frame without an end marker, with padding after it, or with zeros before a header

#### Scenario: Lost USB packet
- **WHEN** a 640×480 MJPEG frame with an end marker loses 512, 1024 or 3060 bytes of its image data at each of 40 positions, so that it has less image data than its size needs, with and without zeros after the frame (`crates/oosst-station/src/camera/luma.rs`)
- **THEN** the station refuses each of these frames

#### Scenario: Frame with restart markers
- **WHEN** an MJPEG frame with a restart marker after each 1, 7, 21 or 200 MCUs loses 512, 1024 or 3060 bytes at each of 60 positions, or loses 1 or 8 complete restart intervals (`crates/oosst-codec/src/jpeg_scan_tests.rs`)
- **THEN** the station refuses each of these frames, and it accepts each complete frame with 4:4:4, 4:2:2, 4:2:0 and 4:4:0 sampling, with and without restart markers, also with bytes of an older frame after the end marker, without Huffman tables, and as a progressive JPEG

### Requirement: FR-CAP-005 List of all camera controls
The station SHALL list all controls of the camera with id, name, type, minimum, maximum, step, default, current value, menu items and flags, on Linux V4L2 and Windows KS. The types SHALL be `int`, `bool`, `menu`, `int_menu`, `button` and `bitmask`; other types SHALL be `unsupported`. A read-only or inactive control SHALL show why it cannot change.

Priority: M (Must) · Milestone: M6 · Ref: 14 §8 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the Camera setup page opens on the simulated camera (`web/e2e/devices.spec.ts`, E2E-08)
- **THEN** it shows "10 CONTROLS" with widgets of the kinds `int`, `bool`, `menu`, `int_menu`, `button` and `bitmask`, "Pixel Rate" is disabled with "Read-only", and "Exposure Time, Absolute" is disabled with "Inactive while Auto Exposure is on"

#### Scenario: Reason of a disabled control
- **WHEN** the station describes the controls of a camera (`crates/oosst-station/src/camera/controls.rs`)
- **THEN** an inactive "Exposure Time, Absolute" next to "Auto Exposure" gives "Inactive while Auto Exposure is on", a read-only control gives "Read-only", an inactive "Gain" without a matching automatic control gives "Inactive while an automatic mode controls it", V4L2 type 8 is `bitmask` and type 7 is `unsupported`

#### Scenario: Headings of the driver
- **WHEN** a V4L2 driver lists the control classes "User Controls" and "Camera Controls" (type 6) between its controls (`crates/oosst-station/src/camera/controls.rs`)
- **THEN** the control list does not have them, because a class is the heading of a group and not a control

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

#### Scenario: A save that fails
- **WHEN** the station cannot write its settings file, and a client changes a control value, the mode or the selected camera (`crates/oosst-station/src/camera/devices.rs`)
- **THEN** the client gets the error, and the current profile keeps its camera, mode and control values

#### Scenario: Control change during a change of the profile
- **WHEN** one client changes the name of the current equipment profile, and another client changes a camera control at the same time (`crates/oosst-station/src/ws_settings_race_tests.rs`)
- **THEN** the profile has the new name and the new control value, in the library and for the next open of the camera

#### Scenario: Read of the controls during a capture
- **WHEN** a capture of the camera runs, and a client reads the control list or the device list (`crates/oosst-station/src/camera/devices.rs`)
- **THEN** the station writes no value to the camera, and a control whose value was not applied at the last open still has its re-apply error

#### Scenario: Read of the controls without a capture
- **WHEN** no capture of the camera runs, and a client reads `GET /api/v1/devices/cameras/{id}/controls`
- **THEN** the station applies the stored values first, because the device can lose them, and the device list `GET /api/v1/devices/sources` still writes nothing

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

#### Scenario: Loss while the worker ends
- **WHEN** the microphone stops, and the audio worker ends at the same moment (`crates/oosst-station/src/audio_tests.rs`)
- **THEN** the worker has the reason, and the diagnostics count the loss with its detection time, also when the microphone is back at the next open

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

#### Scenario: Start of a camera session
- **WHEN** a camera session starts or continues after a pause, and the station still opens the camera (link `idle`, `running: false`) (`web/src/deviceBanners.test.ts`, `web/src/stationStatus.test.ts`)
- **THEN** the Live page shows no camera banner, and it shows "Camera lost: no frames" when three answers of the diagnostics in this session, 2 s apart, have no new frame

### Requirement: FR-CAP-009 Enumerate and select audio inputs
The station SHALL list the audio inputs with stable ids and SHALL open the selected input. With `auto` (the default) it SHALL use the microphone of the selected camera, also when it appears later, else the system default. A running capture SHALL follow a new selection. A camera session SHALL open the input, unless the user stopped it. Another input SHALL never replace a lost selected input.

Priority: M (Must) · Milestone: M6 · Ref: 09 §2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the inputs are "Monitor of WN Camera", "Built-in Audio Analog Stereo" and "WN Camera Mono" (`crates/oosst-core/src/devices/identity.rs`)
- **THEN** `auto` with the WN camera opens "WN Camera Mono" as the camera microphone, `auto` without a camera opens the system default, `default` opens the system default, `mic:Built-in Audio Analog Stereo` opens that input, and the lost `mic:Gone` is `Missing`

#### Scenario: Input ids
- **WHEN** the inputs are "Mic", "WN Camera Mono" and "Mic" (`crates/oosst-core/src/devices/identity.rs`)
- **THEN** the ids are `mic:Mic`, `mic:WN Camera Mono` and `mic:Mic#2`

#### Scenario: Camera microphone by USB identity
- **WHEN** a sound card has the USB identity of the camera (`crates/oosst-core/src/devices/identity.rs`, `crates/oosst-station/src/camera/sysfs.rs`)
- **THEN** its input wins over a name match, a card of the same model with the serial `SN9` is not this camera, an onboard card has no USB identity, and the short camera name "Cam" matches no input

#### Scenario: Two cameras with similar names
- **WHEN** the sound cards "WN Camera" and "WN Camera VGA" are connected, in each order (`crates/oosst-station/src/camera/sysfs.rs`)
- **THEN** the input "WN Camera VGA Mono" has the identity of the card "WN Camera VGA", and the input "WN Camera Mono" has the identity of the card "WN Camera"

#### Scenario: No input at all
- **WHEN** no audio input is connected, for example after the unplug of the only USB microphone (`crates/oosst-core/src/devices/identity.rs`, `crates/oosst-station/src/audio/input.rs`)
- **THEN** `auto` and `default` are `Missing`, with or without a camera, and the loss reason is "Microphone lost: no audio input is connected"

#### Scenario: Camera microphone returns
- **WHEN** the selection is `auto`, the capture runs on the system default because no camera microphone was found, and then the camera microphone is listed again, after a replug or after a later selection of the camera (`crates/oosst-core/src/devices/identity.rs`, `crates/oosst-station/src/audio.rs`)
- **THEN** the station opens the camera microphone within 2 s, and the selections `default` and `mic:<name>` never change the running input

#### Scenario: A camera session opens the microphone
- **WHEN** no capture runs and the user starts a camera session, then stops the capture and starts another camera session (`crates/oosst-station/tests/session_microphone.rs`, `crates/oosst-station/src/audio_tests.rs`)
- **THEN** the station opens the selected input for the first session without a command of the user, tries again each second when the open fails, and does not open it for the second session

#### Scenario: The user stops the microphone during an open
- **WHEN** a session or the supervisor decides to open the input, and the user stops the capture before the open (`crates/oosst-station/src/audio_tests.rs`)
- **THEN** the input stays closed until the user starts it

#### Scenario: Failed start command in a session
- **WHEN** a camera session wants the input, a start command for a missing input fails, and the session ends (`crates/oosst-station/src/audio_tests.rs`)
- **THEN** the station does not try to open an input again

#### Scenario: Start command during a retry of the supervisor
- **WHEN** the supervisor decides to open the lost input again, and the user starts another configuration before the open (`crates/oosst-station/src/audio_tests.rs`)
- **THEN** the configuration of the user stays open

#### Scenario: Another selection
- **WHEN** a capture runs and the selected input changes to an input that is not connected, for example with another equipment profile, and then back to the first input (`crates/oosst-station/src/audio_tests.rs`)
- **THEN** the former input stops and the link is `lost` for the new input, and then the first input runs again; without a wanted capture, or after a stop of the user, a new selection opens no input

#### Scenario: Another selection on the Sound page
- **WHEN** a capture runs and the user selects another input in Settings → Sound (`web/src/AudioSettings.test.tsx`)
- **THEN** the page stores the selection without a stop of the capture, and the station opens the selected input

#### Scenario: Another camera
- **WHEN** `auto` runs on the microphone of the camera and the user selects another camera, with or without a microphone (`crates/oosst-core/src/devices/identity.rs`)
- **THEN** the station opens the microphone of the new camera or the system default, and `default` and `mic:<name>` keep their input

#### Scenario: Null device of ALSA
- **WHEN** a Linux system without a sound server lists the ALSA device `null`, "Discard all samples (playback) or generate zero samples (capture)" (`crates/oosst-station/src/audio/input.rs`)
- **THEN** the input list does not have it, and when no other input is connected, `auto` and `default` are `Missing`

### Requirement: FR-CAP-010 Capture audio with per-period host timestamps
The station SHALL stamp each audio period with the host time and map sample indices to the session clock with a robust fit t(n) = a + b·n over 10 s, without pairs more than 2 ms from the line. It SHALL use the nominal rate until the fit spans 0.5 s, restart the fit after a clock jump or lost sound, give each sound the fit of its side of the restart, and expose the RMS residual and the drift.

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

#### Scenario: The sound card drops sound
- **WHEN** the capture thread is late, and ALSA reports an overrun of the sound card (`crates/oosst-station/src/audio/alsa_read.rs`, `web/src/diagnostics.test.ts`)
- **THEN** `input_overruns` of the audio status counts it and the diagnostics show a warning; a removed microphone is no overrun; without ALSA the value is null

#### Scenario: Lost sound with a sound server
- **WHEN** sound is lost before the station gets it, for example 160 ms, and the system does not tell it (`crates/oosst-core/src/audio/clock.rs`, `web/src/DiagnosticsView.test.ts`)
- **THEN** the fit restarts one time within 0.15 s, and the diagnostics show the count of the restarts without a warning, because a computer that slept has one too

#### Scenario: Shot near lost sound
- **WHEN** 160 ms of sound is lost, and a shot sounds 20 ms before the hole or 23 ms after it (`crates/oosst-station/src/audio_tests.rs`, `crates/oosst-core/src/audio/clock.rs`)
- **THEN** the station keeps the complete candidate until the fit is sure, and the time of the shot is within 1 ms of its true time

#### Scenario: Stereo input to one channel
- **WHEN** a stereo input has a louder right channel, and `audio.channel_mode` is `max` or `mix` (`crates/oosst-core/src/audio/channels.rs`, `RELEASING.md`)
- **THEN** `max` uses the right channel after the first 0.1 s block and follows the higher RMS of the last 2 s; `mix` uses the mean; a mono input passes unchanged; the audio status shows the input channels, the mode and the selected channel

#### Scenario: Input without a microphone
- **WHEN** the left input has no microphone and a constant offset of 0.2 or 50 Hz hum with the amplitude 0.2, the right input has a sound with the amplitude 0.01, and `audio.channel_mode` is `max` (`crates/oosst-core/src/audio/channels.rs`)
- **THEN** the station uses the right input

#### Scenario: Residual limit
- **WHEN** the host times of the audio periods have a uniform jitter of ±0.4 ms, ±0.8 ms and ±1 ms (`crates/oosst-core/src/audio/clock.rs`)
- **THEN** the residual is the RMS value of the jitter within 5 % (231, 462 and 577 µs), so the first two are within the 0.5 ms limit of docs/09 §2.1 and the third is not

#### Scenario: Periods that come together
- **WHEN** the system gives 1, 2, 3 or 4 periods of 5 ms in each wake, with a jitter of ±0.3 ms and a crystal error of 40 ppm (`crates/oosst-core/src/audio/clock.rs`)
- **THEN** the mapped time is within 200 µs of the true time, the drift is 40 ± 20 ppm and the fit does not restart

#### Scenario: One long stall
- **WHEN** 12 periods of 5 ms come together after a stall of 60 ms (`crates/oosst-core/src/audio/clock.rs`)
- **THEN** 11 pairs are outliers and the fit does not restart

### Requirement: FR-CAP-011 Simulator camera and microphone devices driven by scenario files
With `--simulate <scenario.json>` the station SHALL replace the cameras and the microphones with one simulated camera `oosst-sim-camera` and one simulated microphone `oosst-sim-microphone`, driven by the scenario file. Real devices SHALL be hidden. The simulated devices SHALL feed the real pipeline, SHALL take mode and control changes, and SHALL accept injected faults.

Priority: M (Must) · Milestone: M4 · Ref: 19 §4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station runs `testdata/scenarios/accuracy_ap10.json` with a camera session (`crates/oosst-station/tests/simulator_pipeline.rs`)
- **THEN** `devices` is "simulated", the one camera and the first audio input are the simulated devices, the microphone runs, each planned shot gives one shot with a time error ≤ 500 µs, a position error ≤ 0.05 mm and the true score (±1 tenth only near a 0.1 boundary), and a 1.5 s camera disconnect stops and restarts the camera while the session runs

#### Scenario: Scenario file option
- **WHEN** the station starts with `--simulate testdata/scenarios/basic_ap10.json` or `--simulate=testdata/scenarios/basic_ap10.json` (`crates/oosst-station/src/cli.rs`)
- **THEN** both select the scenario file, and `--simulate` without a file is refused

#### Scenario: Simulated camera
- **WHEN** the station uses `testdata/scenarios/basic_ap10.json` (`crates/oosst-station/src/sim/mod.rs`, `crates/oosst-station/src/sim/camera.rs`)
- **THEN** the mode is MJPG 640×480 at 100 fps, the calibration is 1.7 px/mm, only `oosst-sim-camera` is listed and `video0` is refused, the camera has 3 modes (the second at 50 fps) and 10 controls, 30 fps is refused, the preview is a 640×480 JPEG, and frame 3 is at 30 000 µs

#### Scenario: Rendered frames show the true aim
- **WHEN** the core renders the accuracy scenario at −400 ms, −10 ms, 0 and +7 ms of each shot (`crates/oosst-core/src/simulator/scenario_tests.rs`)
- **THEN** the same seed gives the same frame, the detected radius is within 0.5 px, the aim point is within 0.05 mm of the truth, and a frame with the target away gives no detection

#### Scenario: Render-ahead keeps the scenario rate
- **WHEN** one render of a simulated frame takes longer than the frame period, and the sensor asks for the frames of the next indices (`crates/oosst-station/src/sim/render_ahead.rs`)
- **THEN** more than one worker thread renders the frames ahead of their time, each frame has the same bytes as a direct render of its index, and a new script origin or a new rate step gives frames of the new trajectory and step only

### Requirement: FR-CAP-012 Warning for a low delivered frame rate
The station SHALL measure the delivered frame rate over a 2 s window, reported once the window spans 1 s. It SHALL show a banner with both rates and advice while the rate is below `ui.footer.fps_warn_pct` (default 95 %) or above `200 - ui.footer.fps_warn_pct` % (default 105 %) of the requested rate. For a mode above the USB budget, the advice SHALL name the mode.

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

### Requirement: FR-CAP-014 Name of the microphone that the system uses
When a capture runs on the system default input, the audio status, the Sound page and the readiness checklist SHALL name the microphone that gives the sound, when the system tells it. When the system moves the capture to another microphone, the name SHALL change within 6 s, the UI SHALL show a banner and the log a line with both microphones, and the relative level gate G5 SHALL start again.

Priority: S (Should) · Milestone: M9 · Ref: 09 §2

#### Scenario: The system moves the capture
- **WHEN** a capture runs on the default input, and the sound server connects its stream to the input `a`, then to no input, then to `b` (`crates/oosst-station/src/audio/input.rs`)
- **THEN** the status has the microphone `mic:A`, then still `mic:A`, then `mic:B`, and the next sounds have the input id `mic:B`

#### Scenario: Banner after a move
- **WHEN** the system used "USB microphone" at the start of the capture and uses "Headset" now (`crates/oosst-station/src/audio/input.rs`, `web/src/deviceBanners.test.ts`)
- **THEN** a banner of the running session names both microphones and the setting to correct it, and the banner ends when the system uses the first microphone again

#### Scenario: Selected microphone
- **WHEN** a capture runs on the selected input `mic:A` (`crates/oosst-station/src/audio/input.rs`)
- **THEN** the status has no other microphone, and the rules of FR-CAP-009 apply

#### Scenario: Name on the Sound page
- **WHEN** the status has the default input without a microphone name, then with the microphone "Headset" (`web/src/AudioSettings.test.tsx`)
- **THEN** the line is "Input System default input · system default", then "Input Headset · system default"

#### Scenario: Name in the readiness checklist
- **WHEN** the microphone "Headset" gives the sound (`crates/oosst-station/src/readiness_api.rs`, `web/src/readiness.test.ts`)
- **THEN** the microphone line of the checklist is "Running: Headset"

#### Scenario: Audio library without a sound server
- **WHEN** the audio library does not use PulseAudio (`crates/oosst-station/src/audio/source.rs`)
- **THEN** the stream has no server id; on Windows the default input of the input list gives the name, and else the status has no name

### Requirement: FR-CAP-015 The sound of the speakers is not a microphone
The station SHALL NOT use the monitor source of an output for the selections `auto` and `default`. When the system uses such a source as its default input, the station SHALL report the microphone as lost with the reason, and SHALL open the input again when the system has a microphone. The user SHALL still be able to select a monitor source by its name.

Priority: M (Must) · Milestone: M9 · Ref: 09 §2

#### Scenario: Computer without a microphone
- **WHEN** the only input is "Monitor of WN Camera" (`crates/oosst-core/src/devices/identity.rs`)
- **THEN** `auto` and `default` are `Missing`, and the selection of this input by its name opens it

#### Scenario: The microphone goes away
- **WHEN** a capture runs on the system default, and the sound server connects its stream to "Monitor of Speaker" (`crates/oosst-station/src/audio/input.rs`)
- **THEN** the capture ends with the reason "Microphone lost: the computer has no default microphone and uses the sound of its speakers. Connect or select a microphone"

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

### Requirement: FR-CAP-016 Warning for a computer that is too slow
With a calibrated scale, the station SHALL measure the part of the camera frames that it drops in each 5 s. The UI SHALL show a banner with this part and advice from 5 % until a result below 2 %. The log SHALL have a line for each change of the warning and, at most one each minute, for a lost frame. The advice SHALL name the mode of the same format and size with the highest rate up to 90 % of the processed rate, if there is one.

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

#### Scenario: Log line of a lost frame
- **WHEN** a 100 fps camera loses 4 frames in one second, and the station processes the other 96 frames in 12 ms each, 48 of them with a target (`crates/oosst-station/src/camera/drop_log.rs`)
- **THEN** the log has one line with 4 lost frames, 96 processed frames, 48 frames with a target, the mean and the longest processing time of 12 ms, and the number of preview images
- **AND** a loss in each second of 2 minutes gives 3 lines, and each line has the number of lost frames since the line before

#### Scenario: A mode that fits
- **WHEN** a computer processes 61 frames per second of a camera at 640×480 and 100 fps, and the camera also has 60, 50 and 30 fps (`crates/oosst-core/src/devices/bandwidth.rs`)
- **THEN** the suggested mode is 640×480 at 50 fps in the same format, so the calibration stays valid
- **AND** the banner names this mode in place of "a lower frame rate or a smaller image" (`web/src/deviceBanners.test.ts`)
