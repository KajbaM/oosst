## ADDED Requirements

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
