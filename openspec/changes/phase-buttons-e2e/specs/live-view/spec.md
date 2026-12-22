## MODIFIED Requirements

### Requirement: FR-LIVE-006 Session controls in the Live view
The Live view SHALL show the session controls that the session state allows: Start and Cancel in CREATED, Undo shot, Sighters on/off, Preview, Next phase, Pause session or Resume, and End session.

Priority: M (Must) · Milestone: M5 · Ref: 13 §5.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user selects Pause session, Resume and End session in a running free-training session
- **THEN** the status changes to PAUSED, RUNNING and ENDED

#### Scenario: Undo from the controls
- **WHEN** the user selects "Undo shot" (E2E-04)
- **THEN** the last valid shot is deleted, the shot shows in the deleted rows, and the audit log has an `undo` entry

#### Scenario: Controls follow the session actions
- **WHEN** the snapshot actions allow `sighter` or `next_phase`
- **THEN** the controls show "Sighters off" or "Sighters on" with `aria-pressed`, or "Next phase", and the buttons send `session.sighter` or `session.phase.next`

#### Scenario: Next phase and sighters in a session
- **WHEN** the user selects "Next phase" in the sighting phase of a session, or selects "Sighters off" and then "Sighters on" in free training, and shots come after each step (`web/e2e/modes.spec.ts`)
- **THEN** the timer shows the label of the match phase, the first match shot has the number 1, and only the shots while the toggle was on are sighters
