### Fixed

- The station could reject a real shot with "Need 300 ms of continuous tracking" when the camera gave no frames for a short time before the shot, for example on a busy computer. Missing frames do not reject a shot now; frames without the target still do (FR-SHOT-017, `shot-after-missing-frames`).
