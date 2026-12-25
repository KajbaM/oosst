### Fixed

- A zero change is stored for the camera also when the tablet or the browser disconnects before the answer. Before, the next session could start with the former zero (NFR-REL-008, `camera-settings-saves`).

### Changed

- The station writes the camera settings file only when a value changed. This saves writes on an SD card (NFR-REL-009, `camera-settings-saves`).
