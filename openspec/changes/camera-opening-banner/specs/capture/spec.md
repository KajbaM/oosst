## MODIFIED Requirements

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

#### Scenario: Start of a camera session
- **WHEN** a camera session starts or continues after a pause, and the station still opens the camera (link `idle`, `running: false`) (`web/src/deviceBanners.test.ts`, `web/src/stationStatus.test.ts`)
- **THEN** the Live page shows no camera banner, and it shows "Camera lost: no frames" when three answers of the diagnostics in this session, 2 s apart, have no new frame
