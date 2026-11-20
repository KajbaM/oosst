## ADDED Requirements

### Requirement: FR-EXT-004 Generic timeline-lane component able to plot any numeric stream
The web client SHALL have one timeline-lane component that plots any list of time-stamped numeric series, with a label, a unit, optional reference lines and optional time markers. Each History shot lane SHALL use this component.

Priority: S (Should) · Milestone: M8 · Ref: 18 X6 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Any numeric series
- **WHEN** the component gets a series of (t_us, value) pairs with a label and a unit, where some values are `null`
- **THEN** it plots the series against the time relative to the shot, with a gap at each `null` value, and shows the label and the unit

#### Scenario: History lanes use the component
- **WHEN** a user opens a stored shot in History
- **THEN** the distance, X/Y, speed and audio lanes are instances of the same lane component
