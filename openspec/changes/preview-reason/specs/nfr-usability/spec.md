## MODIFIED Requirements

### Requirement: NFR-USA-005 Every error message says what happened and what to do next
Each error message SHALL say what happened and what the user can do next. No failure SHALL be silent: the station SHALL report a device loss, a storage failure and a refused file to the user.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the camera link is lost with an error, the microphone link is lost, or the camera delivers 25.0 of 50 fps (`web/src/deviceBanners.test.ts`)
- **THEN** the banners read "Camera lost: Camera disconnected: the device node is gone. Reconnecting (attempt 3)… Pause the session if this takes long.", "Microphone lost: no audio for 500 ms. Reconnecting… No shots are detected." and "Camera delivers 25.0 fps of the requested 50 fps. Turn off auto-exposure priority (Exposure, Dynamic Framerate) or use a shorter exposure."

#### Scenario: A file of a newer version tells the user what to do
- **WHEN** the user imports a `.oosst` file of a newer schema version, or the station opens a newer library (`crates/oosst-station/tests/session_archive.rs`, `crates/oosst-station/src/history/tests.rs`)
- **THEN** the message contains "newer station" and nothing changes

#### Scenario: A storage failure is not silent
- **WHEN** the history writer refuses a shot write during a session (`crates/oosst-station/src/session_actor/tests.rs`)
- **THEN** the action gives an error that contains "History write failed", the session becomes `paused`, and no uncommitted shot is published

#### Scenario: A failed read does not show "Loading"
- **WHEN** the read of the shooters, the equipment profiles, the presets, the camera modes or the camera controls fails (`web/src/lateAnswers.test.tsx`)
- **THEN** the page shows the error, and no text says that the page still loads the data

#### Scenario: A camera that is not connected before a session
- **WHEN** no session runs, no capture runs and the user removes the selected camera (`crates/oosst-station/tests/readiness.rs`, `web/src/readiness.test.ts`)
- **THEN** the camera item of the readiness is `fail` with `present` false, and its line shows "The camera is lost. Connect it again."

#### Scenario: The reason of a preview without a picture
- **WHEN** a client opens the preview of a camera that is not connected, is in use, or has no access rights for the user of the station (`crates/oosst-station/tests/preview_limits.rs`, `web/src/CameraPreview.test.ts`)
- **THEN** the preview answers 503 with the reason, and the Camera page and the preview window show "OOSST cannot use the camera." and the reason
