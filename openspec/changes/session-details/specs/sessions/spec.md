## ADDED Requirements

### Requirement: FR-SES-013 Correct the details of a session
The History SHALL let the owner and a coach change the title, the shooter, the notes, the tags and the conditions of an ended session. The change SHALL NOT change a shot, a trace or a score. The hub SHALL let the user change the name of a shooter, and its next session with this shooter SHALL show the new name on each lane.

Priority: S (Should) · Milestone: - · Ref: 13 §6, 17 §4.4 · Origin: change `session-details`, 2026-12-29

#### Scenario: Correction in the History
- **WHEN** the user opens an ended session in the History, clicks "Edit details", changes the session name, selects another shooter and saves (`web/e2e/sessionMeta.spec.ts`)
- **THEN** the header, the session details and the session list show the new values, and the notes and tags stay

#### Scenario: Shooter of a stored session
- **WHEN** a client sends `PATCH /api/v1/sessions/{id}` with `shooter_id` during the session, after its end, and after the start of the next session (`crates/oosst-station/tests/session_metadata.rs`)
- **THEN** the session list finds the session with the new shooter only, and `null` removes the shooter

#### Scenario: Refused shooter
- **WHEN** the body has an unknown `shooter_id` together with a new title
- **THEN** the station answers 400 `invalid_args` and changes neither the shooter nor the title

#### Scenario: Name corrected on the hub
- **WHEN** a lane has the shooter "Ana K." and the hub opens a session with the same shooter id and the name "Ana" (`crates/oosst-station/tests/session_setup.rs`)
- **THEN** the session has the name "Ana", and the stored shooter of the lane stays "Ana K."
