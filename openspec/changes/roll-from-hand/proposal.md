## Why
The project owner reported on 2026-12-27 that the roll cannot be set, neither with the wizard nor by hand. There are two causes:
- The roll step of the wizard waited until the target stayed within 4.5 px for 0.5 s. A free hand does not do this. In 45 507 samples of a free-hand session of the owner, the smallest spread in 0.5 s was 9.4 px and the median was 41 px. So the step never ended. It worked only with a gun on a rest.
- The station refused a manual change of the orientation or the roll during a session. The wizard starts a session and leaves it running. The reason of the refusal showed below the version lists, far from the field.

## What Changes
- The roll step finds a sweep by its shape: a motion along one line that goes there and back, for some seconds. The gun does not have to be still.
- A wrong vertical sweep does not end the step. The user can continue, and a correct vertical sweep replaces the wrong one.
- A manual change of the orientation or the roll applies from now during a session, as an accepted wizard step does. The earlier samples and shots keep their version. The restore of an earlier version still needs the end of the session.
- The page shows a refused change directly below the fields.

## Impact
Capability: calibration (FR-CAL-005, FR-CAL-015). Code: `crates/oosst-core/src/wizard/roll.rs`, `crates/oosst-station/src/calibration_api.rs`, `web/src/CalibrationSettings.tsx`, `web/src/CalibrationWizard.tsx`. The test of the refused manual change during a session now expects the change.
