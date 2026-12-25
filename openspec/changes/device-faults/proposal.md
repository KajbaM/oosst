## Why

A review of the camera and the microphone code found faults that the user does not see, or sees with a wrong reason:

- A panic of the audio worker ended the thread, but the microphone stayed "running". The station found no more shots and showed no banner.
- After the selection of another camera, the state "connected" of the former camera stayed. The end of the former capture could show a loss of the new camera.
- At 5 fps (automatic exposure in weak light), "Find target" and "Lock scale" refused most checks with "Camera processing is falling behind". The advice to lower the frame rate made the problem worse.
- One control that the station could not read stopped the open of the camera. An error of a stored value that the camera refused went nowhere.
- An error of the Windows camera list gave an empty list, so the page said that no camera was connected.
- The stream list and the wizard showed the saved mode while the camera ran in a fallback mode.
- The message for an absent camera showed two times with different words.

## What Changes

- A panic of the audio worker is a lost microphone. The supervisor opens the microphone again.
- The camera link follows the selection at the time of each report.
- The age limit of the newest frame is 100 ms, or two periods of the delivered rate when this is longer, and at most 1 s.
- A control error at the open goes to the log, and the camera opens.
- The camera list gives its error to the client (503).
- The stream list and the wizard read the mode that runs.
- One text for an absent camera: "is not connected".

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `capture`: FR-CAP-001, FR-CAP-002, FR-CAP-007 and FR-CAP-008, one or two new scenarios each.
- `calibration`: FR-CAL-004, a scenario for a slow camera.

## Impact

- `oosst-station`: `audio.rs`, `camera.rs`, `camera/`, `sources.rs`, `wizard_device.rs`, `main.rs`. `GET /api/v1/devices/cameras` can give 503. No change of the settings or of the database.
