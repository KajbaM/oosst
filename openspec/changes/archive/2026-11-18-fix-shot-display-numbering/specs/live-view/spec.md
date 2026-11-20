## MODIFIED Requirements

### Requirement: FR-LIVE-003 Last-shot card, series strip and classic-column shot table (column…
The system SHALL satisfy this requirement: Last-shot card, series strip and classic-column shot table (column choice per client).

Priority: M (Must) · Milestone: M5 · Ref: 13 §5.1, §5.3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Last-shot card shows the display number
- **WHEN** the newest valid shot has display_number 3 and record number 4
- **THEN** the last-shot card shows "#03" and the live panel shows "AT SHOT 03"

#### Scenario: Series strip after undo
- **WHEN** the user undoes the last shot of the current series
- **THEN** the series strip shows one shot less and the series total drops by the score of that shot
