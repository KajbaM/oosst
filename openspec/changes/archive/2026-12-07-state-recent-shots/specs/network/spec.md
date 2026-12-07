## ADDED Requirements

### Requirement: FR-NET-010 Bounded session snapshot with a shot list revision
The `state` message, the `welcome` snapshot and the `snapshot` reply SHALL carry at most the last 20 shots of the live session, with `shots_offset` and `shots_revision`. Each change of the shot list SHALL increment `shots_revision` and SHALL send one `shot.*` message with the new value. The UI SHALL keep the full shot list of the live session.

Priority: M (Must) · Milestone: M9 · Ref: 17 §3.4, §3.6 · Origin: OpenSpec change state-recent-shots

#### Scenario: A long session sends a bounded state
- **WHEN** a live session has 25 shots and a client receives the next `state` message
- **THEN** `shots` has the shots 6 to 25 in their session order, `shots_offset` is 5, and `shots_revision` is the revision of the last `shot.*` message

#### Scenario: A short session sends all shots
- **WHEN** a live session has 12 shots and a client receives the next `state` message
- **THEN** `shots` has the 12 shots and `shots_offset` is 0

#### Scenario: REST keeps the full list
- **WHEN** a client calls `GET /api/v1/session` during a live session with 25 shots
- **THEN** the response has the 25 shots, `shots_offset` 0 and the same `shots_revision` as the next `state` message

#### Scenario: Each shot change has a message with the revision
- **WHEN** the session gets a new shot, a follow-through update, a placement correction (FR-CAL-014) and a shot deletion, in this order, with revision 7 before them
- **THEN** each change sends one `shot.*` message, and their `shots_revision` values are 8, 9, 10 and 11, in this order, without a missing value

#### Scenario: The UI keeps the older shots
- **WHEN** the UI shows a live session with 25 shots and a `state` message with the last 20 shots arrives
- **THEN** the shot table and the target show the 25 shots

#### Scenario: The UI loads the list again after a missed revision
- **WHEN** the UI has revision 8 and it receives a `state` or `shot.*` message with revision 10
- **THEN** the UI loads `GET /api/v1/session` and shows its full shot list

#### Scenario: The stored session keeps all shots
- **WHEN** a live session with 25 shots ends and the user opens it in History
- **THEN** History shows the 25 shots
