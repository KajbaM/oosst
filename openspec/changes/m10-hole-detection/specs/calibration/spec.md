## ADDED Requirements

### Requirement: FR-CAL-013 Live-fire hole detection with automatic zero updates
With `calibration.hole_detection.enabled` (off by default), the station SHALL find the new hole of each live shot in steady frames before and after the shot. After K holes with a high confidence it SHALL set `Z_new = Z_old + λ·median(Δ)`, Δ = hole − recorded shot, for future samples only, as a calibration version with the reason `hole`. The session SHALL show each result and each new zero.

Priority: C (Could) · Milestone: M10 · Ref: 10 §6.6a · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: New hole
- **WHEN** a 4.5 mm hole is new in the black, on the paper or on the edge of the black, and the light, the disc centre (0.3 px) and the cant (0.7°) changed at the shot
- **THEN** the hole position is within 0.35 mm and the confidence is high

#### Scenario: No clear hole
- **WHEN** no hole is new, or two holes are new, or a shadow is new
- **THEN** the result is "no change" or has a low confidence, and the zero does not change

#### Scenario: Zero step
- **WHEN** λ is 0.5, K is 3 and the last three Δ are (2, −4), (30, 59) and (3, −5) mm
- **THEN** the first two shots do not change the zero, and the third shot moves it by (1.5, −2) mm

#### Scenario: Zero error of a live session
- **WHEN** a simulated session with live shots has a zero error of (6, −4) mm and hole detection is on
- **THEN** the zero goes to the correct value without a step past it, the stored shots do not move, and the session shows the last hole and the last step

#### Scenario: Zero change between a shot and its result
- **WHEN** the zero changes after a shot, before or after its decision, and before the detector has the result
- **THEN** the zero rule uses the zero that is in the recorded position

#### Scenario: New session before the result
- **WHEN** a new session starts before the result of a shot of the last session
- **THEN** the result does not change the zero, and the new session does not show it

#### Scenario: Detection stops before the result
- **WHEN** the session ends, or the camera, the target or the calibration changes, before the frames after the shot are complete
- **THEN** the session shows the shot with the reason `not_watched`

#### Scenario: Off by default
- **WHEN** the user does not change the settings
- **THEN** the station does not compare frames and does not change the zero

#### Scenario: Large error
- **WHEN** a hole is more than the ring-8 radius from the recorded shot
- **THEN** the hole does not change the zero, and the session shows it as not used
