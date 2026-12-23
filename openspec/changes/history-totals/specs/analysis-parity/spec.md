## MODIFIED Requirements

### Requirement: FR-PAR-007 Session info panel with a selectable scope
History SHALL show a session info panel with every value of docs/11 §4, the best and the worst shot, the score SD and the pace, for a scope that the user selects: the session, one series, one phase, or the shots ticked for the compare. The History session page SHALL show these values only in this panel.

Priority: M (Must) · Milestone: M8 · Ref: 11 §4 · Origin: `docs/design/03-analysis-feature-set.md`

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

#### Scenario: Totals in one place
- **WHEN** the user opens a saved session with 127 shots and the decimal total 1219.4 in History (`web/e2e/history.spec.ts`)
- **THEN** the text "1219.4" shows once in the session analysis, in the info panel (the session list keeps the total of each session, and the series and phase tables keep the total of each row); the header shows the title, the date, the discipline and the ISSF conformity; the info panel shows the best shot, the worst shot, the score SD and the pace (the average time per shot)

#### Scenario: Result scope
- **WHEN** a session has sighters and match shots
- **THEN** the panel first shows the scope "Result (Match shots)" with the total of the session list, and the scope "Session" has all valid shots
