## ADDED Requirements

### Requirement: FR-DATA-005 Import .oosst with conflict handling (transactional)
The station SHALL import a `.oosst` session file in one transaction: a new session is added with its missing dependencies, an identical session changes nothing, and a different session with the same id is replaced only after the user confirms it.

Priority: M (Must) · Milestone: M8 · Ref: 16 §7 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: New session
- **WHEN** the user imports a `.oosst` file of a session that the library does not have
- **THEN** the session is in the History list with all its shots, traces and metrics, and its shooter, equipment profile, calibration profile and custom target are added when the library does not have them

#### Scenario: Identical session
- **WHEN** the user imports a file of a session that the library has with the same content
- **THEN** nothing changes and the answer has `"status": "identical"`

#### Scenario: Conflict
- **WHEN** the user imports a file of a session that the library has with other content
- **THEN** the station answers 409 `conflict` with both titles and start times, and the History view asks "Replace" or "Cancel"; Replace imports again with `on_conflict=replace` and the stored session is replaced

#### Scenario: Refused file
- **WHEN** the file is not an OOSST library, has a newer schema version, or does not hold exactly one session
- **THEN** the station answers 400 and the library does not change

#### Scenario: Transaction
- **WHEN** a write fails in the middle of an import
- **THEN** the library has none of the rows of the file
