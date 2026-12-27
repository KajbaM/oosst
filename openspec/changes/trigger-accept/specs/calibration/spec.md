## ADDED Requirements

### Requirement: FR-CAL-017 Trigger as the accept action of a wizard step
In the wizard steps orientation, image quality, scale lock and roll, a shot sound SHALL accept the active step when its result is good. The scale lock SHALL then use only detections before the sound. The target SHALL be in view before the sound. When a trigger accepts nothing, the wizard SHALL show the reason. The sound SHALL NOT become a shot of the session. The user SHALL still be able to accept a step with a click.

Priority: S (Should) · Milestone: M8 · Ref: 10 §6, 13 §7.5

#### Scenario: Snapshot of the scale lock
- **WHEN** the scale lock has a result from a position near the target, and the user then holds the aim from the firing line for 3 s and dry fires
- **THEN** the station accepts and stores the scale of the firing line without a click

#### Scenario: Target not in view
- **WHEN** a shot sound comes while the gun is down
- **THEN** the step stays active, its earlier result stays, and the wizard tells that the target was not in view

#### Scenario: Result with advice
- **WHEN** a shot sound comes and the spread of the radius is more than 2 %, or a check of the image quality failed
- **THEN** the wizard does not accept the step and tells the user to follow the advice or to click Accept

#### Scenario: Noise after the trigger
- **WHEN** a second sound comes less than 1.5 s after a trigger that accepted a step
- **THEN** the wizard does not accept the next step, the sound is no tap of a tap test, and it is no calibration shot when the accepted step was the last one
