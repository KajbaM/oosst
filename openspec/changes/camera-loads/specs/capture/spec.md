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

#### Scenario: Reads of the Camera page
- **WHEN** the user opens the Camera page with a saved camera (`web/src/viewLoads.test.tsx`)
- **THEN** the browser reads the stored camera values, the app settings and the modes one time each

#### Scenario: One read of the frame rates fails
- **WHEN** the preview runs, one read of the frame rates fails and the next one works (`web/src/viewLoads.test.tsx`)
- **THEN** the page shows the error after the first read and no error after the second read
