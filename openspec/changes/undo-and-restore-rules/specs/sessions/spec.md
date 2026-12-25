## MODIFIED Requirements

### Requirement: FR-SES-006 Undo, restore and delete with audit
The engine SHALL soft-delete the last valid shot on Undo, delete any shot on Delete and give a deleted shot back on Restore, with an audit entry for each change. Deleted shots SHALL have no display number, and the later shots SHALL be renumbered.

Priority: M (Must) · Milestone: M4 · Ref: 12 §4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a free-training session has 12 shots, the user deletes shot 3, presses Undo and then restores shot 3
- **THEN** the delete writes a `delete` audit entry, shot 3 has no number and shot 4 becomes number 3, Undo deletes shot 12, a second delete of shot 12 and a restore of a shot that is not deleted are refused, and after the restore shot 11 is number 11 again

#### Scenario: Undo renumbers the next shot
- **WHEN** a session has practice shots 1, 2 and 3, the user presses Undo, and the shooter fires one more shot
- **THEN** every view shows the new shot as number 3, and no view shows the number 4

#### Scenario: Delete renumbers the later shots
- **WHEN** the user deletes shot 2 of shots 1 to 4
- **THEN** the shot table, the last-shot card and the History table show the remaining shots as 1, 2 and 3, and the deleted row shows no number

#### Scenario: Restore puts the number back
- **WHEN** the user restores the deleted shot
- **THEN** every view shows the original numbers 1 to 4 again

#### Scenario: Button names use the shown number
- **WHEN** a screen reader reads the Replay, Delete or Restore button of a shot row
- **THEN** the button name contains the number that the row shows, and the button name of a deleted row identifies the shot without a display number

#### Scenario: Undo after an exclusion
- **WHEN** a session has shots 1 and 2, the user excludes shot 2 and presses Undo
- **THEN** shot 1 is deleted, shot 2 is still excluded, and a second Undo is refused
