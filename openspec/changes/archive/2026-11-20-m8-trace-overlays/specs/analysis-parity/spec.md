## ADDED Requirements

### Requirement: FR-PAR-004 All traces view
History SHALL overlay the traces of every valid shot of a scope: the series of the selected shot, the phase of the selected shot, or the whole session. The traces SHALL use the same window, position modes, colours and legend as the shot compare (FR-REP-004).

Priority: M (Must) · Milestone: M8 · Ref: 13 §6.1 · Origin: `oosst-spec/docs/03-analysis-feature-set.md`

#### Scenario: All traces of the session
- **WHEN** the user selects All traces with the scope "Session" in a session with 12 valid shots and 1 deleted shot
- **THEN** the target shows 12 traces, and the deleted shot has no trace

#### Scenario: All traces of a series
- **WHEN** the user selects All traces with the scope "Series" while shot 13 of series 2 is selected
- **THEN** the target shows the traces of the valid shots of series 2 only

#### Scenario: Leave the overlay
- **WHEN** the user selects "Single trace"
- **THEN** the target shows the replay of the selected shot again
