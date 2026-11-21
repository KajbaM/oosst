## ADDED Requirements

### Requirement: FR-REP-007 Exports from Replay (CSV, PNG/SVG, PDF, .oosst)
The History (replay) view SHALL offer every session export of FR-DATA-004 from its Export menu.

Priority: M (Must) · Milestone: M8 · Ref: 13 §6.3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Export menu in the History session view
- **WHEN** the user opens a saved session in History
- **THEN** the session header has an Export menu with Shots (CSV), Trace (CSV), Summary (JSON), Target (PNG) and Target (SVG), and each entry downloads the file of FR-DATA-004

#### Scenario: Trace export follows the selection
- **WHEN** a shot is selected and the user exports the trace CSV
- **THEN** the file has the trace of that shot only; with no shot selected, it has the traces of all valid shots

#### Scenario: Session file from Replay
- **WHEN** the user selects "Session file (.oosst)" in the Export menu of History
- **THEN** the station gives the session file of FR-DATA-004

#### Scenario: PDF from Replay
- **WHEN** the user exports the PDF report from History
- **THEN** the dialog of FR-PAR-015 asks for the sections and downloads the PDF
