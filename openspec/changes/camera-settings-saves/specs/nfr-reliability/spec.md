## MODIFIED Requirements

### Requirement: NFR-REL-008 A slow camera does not stop the station
A camera driver call of an API request SHALL NOT run on a worker of the async runtime. While a camera does not answer, the station SHALL answer the other requests and SHALL continue the live streams. A mode change, a control change, a scale lock and a zero change SHALL be stored also when the client leaves before the answer.

Priority: M (Must) · Milestone: - · Ref: 14 §8.1

#### Scenario: More camera requests than workers
- **WHEN** the simulated camera needs 1.5 s for each answer (`camera.answer_ms`), and 6 clients at the same time read the camera list, the modes or the controls, select the camera, write a control or check the target (`crates/oosst-station/tests/slow_camera.rs`)
- **THEN** each camera request gets its answer, and `GET /api/v1/info` answers in less than 700 ms during that time

#### Scenario: The client leaves before the answer
- **WHEN** the request of a mode change, a control change or a scale lock ends before the camera answers (`crates/oosst-station/src/main.rs`)
- **THEN** the change continues, and the station stores it

#### Scenario: The client leaves before the answer of a zero change
- **WHEN** a client sends `POST /api/v1/session/zero` during a camera session and leaves before the answer (`crates/oosst-station/src/ws_calibration_tests.rs`)
- **THEN** the session, the camera calibration and the calibration version all get the new zero

### Requirement: NFR-REL-009 A power cut does not damage the settings
The station SHALL replace a settings file, the station list or the tokens of the hub only with a file whose data is on the disk. When the station cannot read such a file at the start, it SHALL start with the default values, SHALL show the reason for a settings file, and SHALL accept the next save. That save SHALL keep the damaged file as `<name>.damaged.json`.

Priority: M (Must) · Milestone: - · Ref: 14 §10

#### Scenario: Damaged camera settings
- **WHEN** the camera settings file is empty, has only zeros or is not complete, the station starts, and a client changes a trace setting (`crates/oosst-station/src/camera/platform.rs`)
- **THEN** the station stores the change, `station-settings.v1.damaged.json` has the content of the damaged file, and the next start reads the settings without an error

#### Scenario: Damaged app settings or hub tokens
- **WHEN** the app settings file or the token file of the hub is damaged, and the station saves a new value (`crates/oosst-station/src/app_settings.rs`, `crates/oosst-station/src/hub_pairing.rs`)
- **THEN** the station stores the value and keeps the damaged file

#### Scenario: A write that fails
- **WHEN** the station cannot write the temporary file (`crates/oosst-station/src/stored_file.rs`)
- **THEN** the save fails with an error, and the former file and the values in use do not change

#### Scenario: Slow disk
- **WHEN** the disk does not answer during a save of the camera settings (`crates/oosst-station/src/camera/platform.rs`)
- **THEN** the vision thread reads the former settings without a wait

#### Scenario: Equal settings
- **WHEN** the station saves camera settings that are equal to the stored settings (`crates/oosst-station/src/camera/platform.rs`)
- **THEN** the station does not write the file, and it writes the file again when the file is absent or damaged
