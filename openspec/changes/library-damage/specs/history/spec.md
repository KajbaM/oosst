## MODIFIED Requirements
### Requirement: FR-HIST-001 Per-shooter session list with filters (discipline, mode, date)
The History session list SHALL filter by shooter, discipline, session mode and date range, alone or together. Each filter of the History sidebar SHALL show its complete text.

Priority: M (Must) · Milestone: M8 · Ref: 13 §6 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Shooter filter
- **WHEN** the user selects the shooter "Ana" in the History scope group
- **THEN** the list shows only the sessions of Ana, and the count shows "<shown> of <total> sessions"

#### Scenario: Shooter and discipline
- **WHEN** the user selects the shooter "Ana" and the discipline "10 m Air Pistol"
- **THEN** the list shows only Ana's 10 m Air Pistol sessions

#### Scenario: Filters fit the sidebar
- **WHEN** History opens at 1280×800 and at 820×1180 (`web/e2e/controlStyle.spec.ts`)
- **THEN** each filter is in its own row at the width of the sidebar, and each select and date input shows its complete text, for example "All disciplines" and not "All discipline"

#### Scenario: Unreadable session
- **WHEN** the library has one good session, one ended session with damaged data and three open sessions with damaged data (no JSON, no UTF-8 text, a blob), and the station starts (`crates/oosst-station/src/history/tests_backup.rs`)
- **THEN** the library opens, the list has the good session and four sessions with the status `unreadable`, the progress view has the good session only, and the detail of a damaged session gives an error that names it

#### Scenario: Damaged column
- **WHEN** one column of one session row has a value of a wrong type or a text that is not UTF-8 (`crates/oosst-station/src/history/tests_backup.rs`)
- **THEN** the list has all the other sessions, and the damaged session is in the list too, with the status `unreadable` when the list cannot read its times or its data
