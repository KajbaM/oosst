### Fixed

- On Linux, the thread that takes the sound from the microphone has the same raised priority as the camera (NFR-PERF-011, `audio-thread-priority`). Before, a busy computer, for example a Raspberry Pi, could lose sound between the camera frames.
