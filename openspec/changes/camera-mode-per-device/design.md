# Design: camera-mode-per-device

## Decisions

- **D1: the settings file is the memory per camera.** It already has the last mode and the last control values of each camera (`modes`, `controls`). The selection of a camera copies them into the profile. So a change from camera A to camera B and back gives the values of A again.
- **D2: a profile without a camera keeps its values when the station has none for the selected camera.** An imported profile can have a mode before the user selects a camera.
- **D3: the mode check is at the open.** A profile from before this change can already have a wrong mode. The station compares the saved mode with the mode list of the camera. A mode that is not in the list can never open, so another mode is always better than an error. The log has a warning, and Settings shows the active mode.

## Risks

- One more read of the mode list at each camera open. A camera open already reads this list for the bandwidth check.
