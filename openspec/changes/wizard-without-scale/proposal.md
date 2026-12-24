## Why

On a new station, the Live view says "No calibration for this target. Run the calibration wizard." But the wizard did not start: "Lock the camera scale for this target in Settings first". The scale lock is a step of the wizard itself, and the user guide starts with the wizard. So each new user stopped at the first step.

No test showed the defect, because the simulated camera always had an exact calibration.

## What Changes

- The wizard starts without a scale of the camera for the target.
- Camera samples without a scale go to the wizard with their raw pixels. They have no aim point.
- The user cannot skip the scale lock when the camera has no scale. Its accept creates the calibration of the camera.
- A wizard that stops before the first scale lock leaves no session.
- The scenario option `camera.calibrated` = false simulates the camera of a new station.
- The error of a new camera session without a scale names the wizard.

## Capabilities

### Modified Capabilities
- `calibration`: FR-CAL-007 has three new scenarios.
- `modes`: FR-MOD-008 has a new scenario. The swap dialog locks the scale of a target that the camera has no scale for. Before, the user could only skip the break.

## Impact

`oosst-core` (`wizard`, `simulator/scenario.rs`), `oosst-station` (`camera.rs`, `camera/aim.rs`, `calibration_sync.rs`, `wizard_api.rs`, `session_api.rs`, `session_actor`), web (`CalibrationWizard.tsx`, `wizardAccept.ts`).
