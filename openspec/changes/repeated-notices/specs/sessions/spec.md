## MODIFIED Requirements

### Requirement: FR-SES-004 End-of-session summary
When a session ends, the Live view SHALL show the End of session summary with the totals per shot kind, the group statistics and the metric averages. Discard in the summary SHALL show a toast with Undo for 10 s.

Priority: M (Must) · Milestone: M5 · Ref: 12 §7 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a free-training session with 10 shots ends, the user selects Discard session in the summary and then Undo discard in the toast "Session discarded" (E2E-01)
- **THEN** the dialog "End of session summary" shows the practice total, the toast shows the Undo button, and after Undo the session is `ended` again

#### Scenario: Summary shows metrics and group statistics
- **WHEN** the user ends a session
- **THEN** the summary shows metric averages and group statistics per series and for the session

#### Scenario: Countdown of the discard
- **WHEN** the user discards a session and the station sends no state message for 4 s (`web/src/Notifications.test.tsx`)
- **THEN** the toast counts from 10 s to 6 s, and the next state message sets the time of the station
