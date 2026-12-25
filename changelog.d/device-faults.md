### Fixed

- After an internal error of the microphone code, the station shows "Microphone lost" and opens the microphone again. Before, it found no more shots and showed nothing (FR-CAP-008, `device-faults`).
- After the selection of another camera, the camera state belongs to the new camera (FR-CAP-008, `device-faults`).
- "Find target" and "Lock scale" work with a camera that gives only a few pictures per second in weak light (FR-CAL-004, `device-faults`).
- A camera opens also when the station cannot read or set one of its controls. The log shows the reason (FR-CAP-007, `device-faults`).
- When the system cannot list the cameras, the Camera page shows the reason and not an empty list (FR-CAP-001, `device-faults`).
- The wizard and the list of sources show the camera mode that runs, also when the saved mode is not available (FR-CAP-002, `device-faults`).
