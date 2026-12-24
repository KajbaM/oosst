## Why
The trigger pull decides many bad shots, and no other sensor shows it. A [study of 26 air pistol shooters](https://pubmed.ncbi.nlm.nih.gov/40641463/) found that the variation of the trigger force has a moderate to high correlation with the stability of the pistol (r = 0.56 to 0.72). Elite shooters kept the force after the shot; the force of the sub-elite group was much lower 0.15 s after it.

The hardware is not decided. So this change defines what the station needs from a sensor, not the sensor.

## What Changes
- FR-SEN-024: a trigger force source at 500 to 2000 Hz through `oosst.sensor.v1`, with the raw counts kept.
- FR-SEN-025: a calibration with zero and a known weight, for each gun.
- FR-SEN-026: metrics of the pull and of the follow-through of the finger.
- FR-SEN-027: a force lane and a comparison of the pulls of a session.
- FR-SEN-028: a safety notice that the owner must accept.

## Out of scope
- A shot decision from the force. The sound stays the trigger of the shot (Q-SEN-6).
- A measurement of the trigger weight for equipment control. The rules require a dead weight for it.
- A part that moves, blocks or changes the trigger.
- The force on the grip.

## Impact
Depends on `sensor-streams`. It does not depend on `gun-imu`, but one board can carry both sensors. Capability: `sensors`. Code: `oosst-core` (`sensor::trigger`, analyzers), `oosst-station`, `web/`. Milestone: M13.
