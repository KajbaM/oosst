## MODIFIED Requirements

### Requirement: FR-MOD-008 Per-phase targets with a target-swap break
A preset SHALL set the target face per phase. At a change of the target face, the station SHALL start a target-swap break, load the calibration profile of the new target, and ask for a scale re-lock. Each shot SHALL store its `target_id`.

Priority: M (Must) · Milestone: M7 · Ref: 12 §3.4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Swap break before the rapid stage
- **WHEN** an `issf_25m_pistol_full` session ends its precision stage
- **THEN** the station starts a `target_swap` break, the clients play voice `change_target`, and the UI shows the swap dialog

#### Scenario: Calibration profile and scale re-lock
- **WHEN** the target-swap break starts in a camera session
- **THEN** the station loads the calibration profile for the equipment, the new target and the distance, and the dialog asks for a 1 s steady aim to re-lock the scale

#### Scenario: Confirm continues
- **WHEN** the user presses Confirm, or runs `timer.skip`, in the swap dialog
- **THEN** the next phase starts on the new target, and each later shot stores the new `target_id`

#### Scenario: A target of a later phase is missing
- **WHEN** the user starts a session with a preset whose last phase names a target that the station cannot load
- **THEN** the station refuses the session with an error that names the target

#### Scenario: A target of a later phase is in use
- **WHEN** a session is open and the user deletes the custom target of a later phase
- **THEN** the station answers 409 and keeps the target

#### Scenario: Shots of the former face
- **WHEN** a session has a shot on the first face, and the next phase starts on another face (`web/e2e/modes.spec.ts`)
- **THEN** the Live target does not show this shot on the new face, and the shot drawer of the Coach view shows it on the first face

#### Scenario: Refused scale re-lock
- **WHEN** the station refuses "Accept" in the swap dialog (`web/e2e/wizard.spec.ts`)
- **THEN** the dialog shows the error until the next command of the user

#### Scenario: The camera has no scale for the new target
- **WHEN** the break starts, the camera never had a scale for the new target, and the user does the scale lock of the swap dialog (`crates/oosst-station/tests/target_swap.rs`)
- **THEN** the station stores the scale of the black disc of the new target, Confirm becomes available, and the session counts no skip without a scale
