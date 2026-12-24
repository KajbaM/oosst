## MODIFIED Requirements

### Requirement: FR-EXT-006 One device card for all sources
Settings → Devices SHALL show every source of the station as the same device card: connection state, battery and signal when the source reports them, errors, devices with transport and availability, streams with their rates, and the number of controls. A new source kind SHALL need no UI change.

Priority: M (Must) · Milestone: M6 · Ref: 18 §7 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station lists a connected camera with 2 controls and an `aim.v1` stream at 100 Hz, a lost microphone, and a sensor kind `heart_rate` with battery 81.6 % and signal 64 % (`web/e2e/deviceManager.spec.ts`)
- **THEN** Settings → Devices shows three cards of the same pattern: the camera "Connected" with "aim.v1 at 100 Hz" and "2 controls", the microphone "Not connected" with its error, and the sensor with "Battery 82 % Signal 64 %" and "hr.v1, irregular"

#### Scenario: Source list
- **WHEN** the station answers `GET /api/v1/devices/sources` in simulator mode and with the native adapters (`crates/oosst-station/src/sources.rs`)
- **THEN** each source gives its devices, status, controls and streams through the one adapter interface (FR-EXT-002)

#### Scenario: Absent device
- **WHEN** the capture and the device watcher both find that the selected camera is not connected (`fr_ext_006_an_absent_device_gives_one_message`)
- **THEN** the card shows the message "Camera … is not connected" one time
