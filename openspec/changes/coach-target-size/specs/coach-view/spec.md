## MODIFIED Requirements

### Requirement: FR-COACH-001 Configurable panel grid with Tablet and Wide presets, saved per client
The Coach view SHALL show its panels in a configurable grid with the layout presets Tablet and Wide. Each client SHALL keep its own layout in `oosst.v1.view.coach.layout`. A panel SHALL use the same component and values as in the Live or History view.

Priority: M (Must) · Milestone: M7 · Ref: 13 §5.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Layout presets
- **WHEN** the user selects the layout preset "Tablet" or "Wide" in the Coach view
- **THEN** the grid shows the panel set and the positions of that preset

#### Scenario: Layout is saved per client
- **WHEN** the user hides, shows or moves a panel and reloads the page
- **THEN** the same layout comes back from `oosst.v1.view.coach.layout`, and a second client keeps its own layout

#### Scenario: Panels share one implementation
- **WHEN** the Coach view shows the live target, the composite or the shot table
- **THEN** the panel uses the same component as the Live or History view, with the same values

#### Scenario: Move past a panel that does not show
- **WHEN** the station cannot connect a sensor, and the user moves the panel after the sensor panel up one time
- **THEN** the panel is above the next panel of the list, because the move passes the sensor panel too

#### Scenario: Size of the target
- **WHEN** the Coach view shows in a window of 390×844, 820×1180 or 1366×768 px (`web/e2e/coach.spec.ts`)
- **THEN** the target fills the width or the height of its panel, without an empty band above and below it
