## MODIFIED Requirements

### Requirement: NFR-PORT-005 Exported .oosst files open on any supported OS and, later, in…
An exported `.oosst` file SHALL be a self-contained SQLite file that opens on each supported OS and, later, in the browser-only analysis mode. A station that imports it SHALL get the same session data: snapshot, target, shots, traces and metrics.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** station A exports a session with 3 simulated shots and station B, with another data folder, imports the file (`crates/oosst-station/tests/session_archive.rs`)
- **THEN** the file starts with `SQLite format 3`, the import gives `imported`, station B has the same number of shots and one more equipment profile, and its metrics route gives 200

#### Scenario: Export, delete and import give identical data
- **WHEN** a station exports a session, deletes it and imports the file again (`crates/oosst-station/tests/session_archive.rs`, E2E-10)
- **THEN** the snapshot, the target, the metrics and the traces of every shot are equal to the values before the export
