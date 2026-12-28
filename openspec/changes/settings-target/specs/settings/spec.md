## ADDED Requirements

### Requirement: FR-SET-014 The calibration settings start with the target in use
The calibration settings and the readiness check SHALL use the target of the current or last session. When the station has no session, they SHALL use the target of the last session that this browser created. A target that the user selects in the settings, or in the New session dialog before "Calibrate", SHALL stay selected in the settings until the next session.

Priority: S (Should) · Milestone: M9 · Ref: 13 §7.5

#### Scenario: Target of the last session
- **WHEN** the last session has the 10 m air rifle target and the user opens Settings → Calibration (`web/e2e/live.spec.ts`)
- **THEN** the target of the scale lock is the 10 m air rifle target, and the readiness check asks for this target

#### Scenario: Station without a session
- **WHEN** the station has no session and the last session of this browser had the 50 m rifle target (`web/e2e/live.spec.ts`)
- **THEN** the calibration settings and the readiness check use the 50 m rifle target

#### Scenario: Calibrate from the New session dialog
- **WHEN** the user selects the 50 m rifle target in the New session dialog and presses "Calibrate" (`web/e2e/live.spec.ts`)
- **THEN** the calibration settings show the 50 m rifle target, also after the user opened the Live view in between
