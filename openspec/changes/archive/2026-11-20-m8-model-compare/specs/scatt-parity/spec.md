## ADDED Requirements

### Requirement: FR-PAR-006 Compare with model
History SHALL let the user select another saved session as a model, and SHALL show the model's scope curves (all its valid shots) as a second series on the Distance, Coordination, Shift and Speed graphs.

Priority: S (Should) · Milestone: M8 · Ref: 11 §5 · Origin: `oosst-spec/docs/03-scatt-feature-parity.md`

#### Scenario: Model overlay
- **WHEN** the user selects the session "Best qualification" as the model on the Distance graph
- **THEN** the graph shows the mean R of the current scope and the mean R of the model session, with the model named in the legend

#### Scenario: No model
- **WHEN** the model select is "None"
- **THEN** the graphs show only the current scope

#### Scenario: Graphs without a model curve
- **WHEN** a model is selected and the user opens the Intervals or the Probability graph
- **THEN** that graph shows only the current scope

### Requirement: FR-PAR-014 Shift what-if per session
The station SHALL change the shot delay of a stored session after the fact: each audio shot moves by the change of the delay, its position comes from the stored samples at the new time, and the scores, totals and metrics are derived again with an audit entry per changed shot.

Priority: S (Should) · Milestone: M8 · Ref: 09 §6.1 · Origin: `oosst-spec/docs/03-scatt-feature-parity.md`

#### Scenario: Delay change moves the shots
- **WHEN** a stored session used a delay of 0 µs and the owner sets 20 000 µs
- **THEN** each audio shot time is 20 ms later, its position is the stored aim at that time, its score is computed again, and the session stores `shot_delay_us` = 20000

#### Scenario: Audit and totals
- **WHEN** the delay change moves two shots to other scores
- **THEN** the audit has a rescore entry for each of the two shots, and the session totals use the new scores

#### Scenario: Shots without audio or samples
- **WHEN** a shot has no sound onset, or no stored sample at the new time
- **THEN** the shot keeps its time and position, and the answer lists it as skipped

#### Scenario: Refused requests
- **WHEN** the session is active, or the delay is outside −20 000 to 20 000 µs
- **THEN** the station answers 409 for the active session and 400 for the delay, and changes nothing

#### Scenario: History control
- **WHEN** the owner enters 20000 µs in the History "Shot delay" control and applies it
- **THEN** the History view shows the moved shots and the new scores
