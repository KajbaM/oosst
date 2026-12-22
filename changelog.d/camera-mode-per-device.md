### Fixed

- Change of the camera (FR-CAP-002, FR-PRO-002, `camera-mode-per-device`): the equipment profile no longer keeps the mode and the controls of the former camera. Before, the new camera could fail to open with "Invalid argument (os error 22)". A mode or control change on another camera no longer changes the profile.
