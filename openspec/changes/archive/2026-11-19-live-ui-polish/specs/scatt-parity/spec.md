## MODIFIED Requirements

### Requirement: FR-PAR-003 Zoom shortcuts
The system SHALL satisfy this requirement: Zoom shortcuts: number keys zoom to rings (1 → ring 1 … 9 → ring 9, 0 → ring 10). Double-click a ring to zoom to it. Rubber-band zoom. Reset with double-click on the background or Esc. "Smooth zoom" animation option.

Priority: S (Should) · Milestone: M5 · Ref: 13 §5.1 · Origin: `oosst-spec/docs/03-scatt-feature-parity.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Ring and rubber-band zoom
- **WHEN** the user presses 0 or drags a rectangle
- **THEN** the view zooms smoothly to ring 10 or to the rectangle

### Requirement: FR-PAR-002 Colour-interval model
The system SHALL satisfy this requirement: **Colour-interval model:** before-shot colour, after-shot colour and an ordered list of intervals {begin_ms, end_ms, colour} relative to the shot. Presets "OOSST default" and "SCATT classic". Optional trace-heading highlight of the last `display.trace_heading_ms` (default 0 = off; SCATT style 100 ms).

Priority: M (Must) · Milestone: M5 · Ref: 13 §10.2 · Origin: `oosst-spec/docs/03-scatt-feature-parity.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Custom colour intervals
- **WHEN** the user adds an interval begin_ms -300, end_ms 0 with a colour
- **THEN** the trace uses that colour for samples in the interval, and the preset is saved per client

#### Scenario: Colour-vision-safe palette
- **WHEN** the user selects the CVD palette
- **THEN** every interval colour comes from the CVD-safe palette
