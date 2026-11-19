## MODIFIED Requirements

### Requirement: FR-LIVE-001 Live target rendered exactly from its definition, with zoom modes
The system SHALL satisfy this requirement: Live target rendered exactly from its definition, with zoom modes.

Priority: M (Must) · Milestone: M5 · Ref: 13 §5.1, §10.1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Rubber-band zoom
- **WHEN** the user drags a rectangle on the live target
- **THEN** the view zooms to that rectangle with a smooth animation, and a double-click on the background resets the zoom

### Requirement: FR-LIVE-002 Incremental live trace with colour modes, explicit gaps and dashed…
The system SHALL satisfy this requirement: Incremental live trace with colour modes, explicit gaps and dashed interpolation. It persists until the next episode. Optional ghost.

Priority: M (Must) · Milestone: M5 · Ref: 13 §10.2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Trace smoothing setting
- **WHEN** the user enables trace smoothing
- **THEN** the live trace draws the smoothed polyline from the core and the raw samples stay unchanged

#### Scenario: On-target glow
- **WHEN** the aim point is inside the 10.0 zone and on_target_glow is on
- **THEN** the target shows the glow, and the glow stops when the aim point leaves the 10.0 zone
