## MODIFIED Requirements

### Requirement: FR-MET-001 Classic per-shot metrics
The core SHALL compute the classic per-shot metrics (T, 10.0, 10a0, 10.5, S1, S2, DA, L and the others of docs/11 §2) for each shot from its trace, over the control time before the shot.

Priority: M (Must) · Milestone: M1/M8 · Ref: 11 §2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a shot has a trace that is stationary at the target centre for the whole control time
- **THEN** 10.0 and 10.5 are 100 %, S1 and S2 are 0 mm/s, L is 0 mm, and the values show in the shot table and the last-shot card

#### Scenario: Uncovered time is not outside
- **WHEN** samples are missing in the control window
- **THEN** the percent values use the covered time only, and a coverage below the limit flags the shot as low coverage

### Requirement: FR-MET-004 Group statistics (MPI, ES, MR, R50, SD x/y, minimum enclosing circle)…
The core SHALL compute the group statistics (MPI, extreme spread, mean radius, R50, SD x and y, minimum enclosing circle) for any scope of valid shots.

Priority: M (Must) · Milestone: M1 · Ref: 11 §4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a scope has four valid shots at (5, 0), (−5, 0), (0, 5) and (0, −5) mm
- **THEN** the MPI is (0, 0) mm, the extreme spread is 10 mm, the mean radius and the R50 are 5 mm, and the enclosing circle has its centre at (0, 0) mm and a radius of 5 mm

#### Scenario: Trace group values in the UI
- **WHEN** the user opens session statistics
- **THEN** the UI shows the trace group values from the core for the selected scope

### Requirement: FR-MET-009 Metric registry (key, name, unit, format, help) driving UI columns…
The core SHALL describe each metric in one registry (key, name, short name, unit, decimals, help), and the UI SHALL build its metric columns, selectors and charts from that registry only.

Priority: M (Must) · Milestone: M1 · Ref: 18 §5 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the UI reads `metric_definitions_json` from the core
- **THEN** the shot table column picker, the trend metric select and the chart value selects list every registry metric with its name and unit, and a metric added to the registry shows there without a UI code change
