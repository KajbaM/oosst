## Why

A review of the saves of the camera settings found two faults:

- A zero change during a camera session changes the session first and the camera calibration after that. When the client left between the two steps (a tablet that sleeps, a page that closes), the session had the new zero and the camera kept the former one. The next session started with the wrong zero.
- The station wrote the settings file also when no value changed. Each write waits until the data is on the disk. One zero change wrote the file two times, and each start wrote it again. An SD card of a Raspberry Pi is slow and wears with each write.

## What Changes

- The zero change, the last-shot correction and the numeric zero of the Camera page run in their own task, as a mode change and a scale lock do already. They end also without the client.
- A save of equal camera settings does not write the file. A file that is absent or damaged is written.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-reliability`: NFR-REL-008 (a zero change is stored without the client) and NFR-REL-009 (equal settings).

## Impact

- `oosst-station`: `main.rs`, `zero.rs`, `session_api.rs`, `camera.rs`, `stored_file.rs`. No change of the API, the settings or the database.
