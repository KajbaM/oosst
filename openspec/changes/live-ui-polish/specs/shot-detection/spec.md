## MODIFIED Requirements

### Requirement: FR-SHOT-013 Live audio meter
The system SHALL satisfy this requirement: Live audio meter: noise floor, threshold, peak-hold, candidate markers.

Priority: M (Must) · Milestone: M6 · Ref: 09 §9 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Scrolling envelope plot
- **WHEN** the Microphone page is open
- **THEN** the meter shows a 5 s scrolling envelope with the noise floor, the threshold, peak-hold and candidate markers
