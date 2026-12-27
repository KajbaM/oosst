## Why
The project owner asked on 2026-12-27 that calibration steps use a snapshot at the trigger. In some steps the user must hold the gun on the target and click Accept at the same time. The click moves the gun, and the user cannot stay in the shooting position.

## What Changes
- In the steps orientation, image quality, scale lock and roll, a shot sound accepts the step when its result is good.
- The scale lock measures the last detections before the sound. The result is thus the target from the shooting position, not from the walk to it.
- When a trigger accepts nothing, the wizard shows the reason. The Accept button stays.
- Such a sound is not a calibration shot of the session. Before, a dry shot in these steps made a calibration shot.
- The tap test, the MPI zero and the teach step already use sounds and do not change. The device check does not need an aim, so it keeps the click.

## Impact
Capability: calibration (new FR-CAL-017). Code: `crates/oosst-core/src/wizard/trigger.rs`, `crates/oosst-core/src/wizard/scale.rs`, `crates/oosst-station/src/shot_decision.rs`, `crates/oosst-station/src/session_actor/wizard.rs`, `crates/oosst-station/src/wizard_api.rs`, `web/src/CalibrationWizard.tsx`. The REST answer of the wizard has the new field `trigger`. The stored data does not change.
