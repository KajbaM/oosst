## ADDED Requirements

### Requirement: FR-PAR-007 Session info panel with all fields of 11 §4 (SCATT General Info…
History SHALL show a session info panel with every value of docs/11 §4 for a scope that the user selects: the session, one series, one phase, or the shots ticked for the compare.

Priority: M (Must) · Milestone: M8 · Ref: 11 §4 · Origin: `oosst-spec/docs/03-scatt-feature-parity.md`

#### Scenario: All fields
- **WHEN** the user opens the info panel of a session with valid shots and metrics
- **THEN** it shows n, the integer and decimal totals, the decimal and integer averages, the inner tens, the MPI with its offset and direction, ES, MR, R50, SD x, SD y and radial SD, the MEC radius, `ef_shots`, `ef_trace`, aim stability, aim accuracy, the duration, the average time per shot and the interval stability

#### Scenario: Series scope
- **WHEN** the user selects the scope "Series 2"
- **THEN** every value of the panel uses only the valid shots of series 2

#### Scenario: Ticked shots scope
- **WHEN** the user ticks shots 1, 3 and 5 and selects the scope "Ticked shots"
- **THEN** the panel shows n = 3 and the values of those three shots

#### Scenario: Empty scope
- **WHEN** the selected scope has no valid shot
- **THEN** the panel says that the scope has no shots
