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

#### Scenario: Another camera
- **WHEN** `auto` runs on the microphone of the camera and the user selects another camera, with or without a microphone (`crates/oosst-core/src/devices/identity.rs`)
- **THEN** the station opens the microphone of the new camera or the system default, and `default` and `mic:<name>` keep their input

#### Scenario: Null device of ALSA
- **WHEN** a Linux system without a sound server lists the ALSA device `null`, "Discard all samples (playback) or generate zero samples (capture)" (`crates/oosst-station/src/audio/input.rs`)
- **THEN** the input list does not have it, and when no other input is connected, `auto` and `default` are `Missing`
