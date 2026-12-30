# Range hub

## ADDED Requirements

### Requirement: FR-HUB-024 Lost camera or microphone of a lane
The tile of a connected lane SHALL tell within 3 s after the station of the lane detects it that the camera or the microphone of the lane is lost or is not connected. The text SHALL go away when the device gives data again. A session that uses the simulator SHALL show no such text.

Priority: S (Should) · Milestone: - · Ref: 13 §5.4, 17 §3.8

#### Scenario: Camera disconnects during a session
- **WHEN** the camera of one of 4 lanes disconnects for 4 s (`web/e2e/hub.spec.ts`)
- **THEN** only the tile of this lane shows "Camera lost", and the text goes away after the camera is back

#### Scenario: State of a device
- **WHEN** no capture runs and the selected device is not connected (`fr_hub_024_condition_of_a_device`)
- **THEN** the state is `missing`; it is `lost` when the station wants data from the device and gets none

#### Scenario: Old state
- **WHEN** the hub has no connection to the lane (`web/src/hub/hubModel.test.ts`)
- **THEN** the tile shows the connection state and no device text
