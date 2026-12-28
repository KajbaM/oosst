## ADDED Requirements

### Requirement: FR-REP-012 Import of comparison results
The user SHALL be able to import a file with results for the comparison of FR-REP-011, and to remove it. The core SHALL check the file. An imported result SHALL replace a built-in result with the same id. The station SHALL keep the file in its library. OOSST SHALL NOT download results.

Priority: C (Could) · Milestone: M8 · Ref: 11 §6.2, 13 §6.5, 17 §4.3

#### Scenario: Own results
- **WHEN** a coach or the owner imports a file with the result "club championship" for 10 m air pistol
- **THEN** the choice "Comparison" of an air pistol session has "Club championship", also after a restart of the station

#### Scenario: File with an error
- **WHEN** the user imports a file with another schema, an unknown field, or scores that are not sorted
- **THEN** the station answers 400 `invalid_args`, the dialog shows the reason, and the stored file does not change

#### Scenario: Remove
- **WHEN** the user clicks "Remove imported results"
- **THEN** the choice "Comparison" has only the built-in results

#### Scenario: Viewer
- **WHEN** a client with the role `viewer` opens the dialog
- **THEN** it can select a comparison, and it has no import button
