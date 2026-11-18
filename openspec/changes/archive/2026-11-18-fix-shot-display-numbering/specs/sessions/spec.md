## MODIFIED Requirements

### Requirement: FR-SES-006 Undo, restore and delete with audit
The system SHALL satisfy this requirement: Undo, restore and delete with audit. Display renumbering.

Priority: M (Must) · Milestone: M4 · Ref: 12 §4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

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

### Requirement: FR-SES-007 Series assignment and series totals
The system SHALL satisfy this requirement: Series assignment and series totals.

Priority: M (Must) · Milestone: M1 · Ref: 12 §4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Series follow the session actor
- **WHEN** the user deletes a shot in the first series of 10 shots
- **THEN** the series strip, the series total, the Composite series filter and the session statistics use the core series_index, so the first series contains the next valid shot

#### Scenario: Older sessions without series data
- **WHEN** the session statistics get shots without series_index
- **THEN** the statistics group the shots by the configured series size, as before
