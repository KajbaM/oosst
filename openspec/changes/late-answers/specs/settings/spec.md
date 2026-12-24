## MODIFIED Requirements

### Requirement: FR-SET-005 Calibration page (profiles, versions, wizard, manual edit)
Settings → Calibration SHALL show every calibration profile (equipment and target), the current values of the selected profile, its version history with the changes of each version against its parent, the manual orientation and roll edit, and the calibration wizard for the owner.

Priority: M (Must) · Milestone: M6 · Ref: 13 §7.4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station has two profiles of one camera, and the air pistol profile has the versions `wizard` and then `nudge` (`web/e2e/calibrationProfiles.spec.ts`)
- **THEN** the profile selector lists both profiles with the equipment and the target, selects the profile of the current target, and shows the scale "locked · 1.700 px/mm", the zero "0.50, -0.50 mm" and the A/V offset "12.0 ms"

#### Scenario: Version diff
- **WHEN** the user opens the newest version, whose parent has the zero (0, 0) and the scale mode `auto`
- **THEN** a table lists only the changed fields `scale.mode`, `scale.s_locked` and `zero_mm` with the values before and after, sorted by path (`web/src/calibrationDiff.test.ts`)

#### Scenario: Profile without a version
- **WHEN** the user selects a profile without a version
- **THEN** the history is empty and no current values show

#### Scenario: Manual edit and wizard
- **WHEN** the user applies a manual orientation and roll, or runs a wizard step (`web/e2e/orientation.spec.ts`, `web/e2e/wizard.spec.ts`)
- **THEN** each creates a calibration version of the current profile

#### Scenario: Versions of the selected profile only
- **WHEN** the user selects another profile and the station answers late (`web/src/lateAnswers.test.tsx`)
- **THEN** the versions of the former profile go at once, so that "Restore" cannot send a version of another profile
