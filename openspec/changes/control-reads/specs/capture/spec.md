## MODIFIED Requirements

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

#### Scenario: Read of the controls during a capture
- **WHEN** a capture of the camera runs, and a client reads the control list or the device list (`crates/oosst-station/src/camera/devices.rs`)
- **THEN** the station writes no value to the camera, and a control whose value was not applied at the last open still has its re-apply error

#### Scenario: Read of the controls without a capture
- **WHEN** no capture of the camera runs, and a client reads `GET /api/v1/devices/cameras/{id}/controls`
- **THEN** the station applies the stored values first, because the device can lose them, and the device list `GET /api/v1/devices/sources` still writes nothing
