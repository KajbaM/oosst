## MODIFIED Requirements

### Requirement: FR-CAL-016 Warn when calibration is old (> 14 days), the target changed, or the…
The readiness check SHALL warn when the current calibration version is older than `calibration.max_age_days` (default 14), when the equipment is calibrated for another target but not for this one, when no version exists, or when the scale is not locked.

Priority: S (Should) · Milestone: M6 · Ref: 13 §3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core checks a version of 15 days with the scale mode `auto` and a limit of 14 days (`crates/oosst-core/src/readiness.rs`)
- **THEN** the warnings are `old` with `age_days` 15 and `scale_not_locked`, and a locked or manual version of 14 days with a scale has no warning

#### Scenario: Target changed
- **WHEN** the camera has a locked calibration for the air pistol target and the station answers the readiness check for the air rifle target (`crates/oosst-station/tests/readiness.rs`)
- **THEN** the calibration item is `fail` with the warning `target_changed`, and for the air pistol target it is `ok` with `age_days` 0

#### Scenario: Warning text
- **WHEN** the Live view shows an old calibration of 30 days with the limit 14 (`web/e2e/readiness.spec.ts`)
- **THEN** the item is `warn` and says "The calibration is 30 days old (more than 14). Check it with the calibration wizard."
