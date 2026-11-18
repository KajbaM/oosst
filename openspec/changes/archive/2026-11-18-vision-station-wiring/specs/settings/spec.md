## MODIFIED Requirements

### Requirement: FR-SET-004 Detection page (methods, fusion, parameters, debug preview, stats)
The system SHALL satisfy this requirement: Detection page (methods, fusion, parameters, debug preview, stats).

Priority: M (Must) · Milestone: M6 · Ref: 13 §7.3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: D2 and D3 parameters are editable
- **WHEN** the user changes a D2 or D3 parameter in Settings, Detection
- **THEN** the station validates it against the settings schema range, applies it on the next frame and the page shows the read-back value

#### Scenario: Debug preview overlay
- **WHEN** the user selects a debug view mode on the Detection page
- **THEN** the preview shows the matching debug overlay from the station debug channel
