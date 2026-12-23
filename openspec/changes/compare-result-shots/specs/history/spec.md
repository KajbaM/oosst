## MODIFIED Requirements

### Requirement: FR-HIST-005 Side-by-side comparison of two sessions
History SHALL compare the open session with a second saved session: the session info values of docs/11 §4 and the mean of each visible metric of both sessions, with the difference, computed by the core. The user SHALL be able to use the second session as the model of the scope graphs.

Priority: S (Should) · Milestone: M8 · Ref: 11 §6 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Values side by side
- **WHEN** session A has 10 valid shots with the total 98.5 and session B has 10 valid shots with the total 95.0, and the user selects B in the Compare panel of A
- **THEN** the panel shows the totals 98.5 and 95.0 and the difference +3.5, and the other session info values of both sessions

#### Scenario: Metric means
- **WHEN** the visible metric `aiming_time_s` has the means 6.0 s in A and 7.5 s in B
- **THEN** the panel shows 6.0, 7.5 and −1.5 for `aiming_time_s`

#### Scenario: Use as model
- **WHEN** the user selects "Use as model"
- **THEN** the scope graphs show session B as the model

#### Scenario: No second session
- **WHEN** no second session is selected
- **THEN** the panel shows only the session select

#### Scenario: Shots that are not in the result
- **WHEN** session B also has a deleted shot, an excluded shot and a sighter (`web/e2e/sessionCompare.spec.ts`)
- **THEN** the values of B are the values of its 5 result shots, as in the session info
