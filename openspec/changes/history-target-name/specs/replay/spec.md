## ADDED Requirements

### Requirement: FR-REP-013 Names in the session list
The session list of History SHALL show the name of the target of each session, from the copy of the target that the session stores. The search SHALL find this name. When the copy cannot be read, the list SHALL show the id of the target. Each page SHALL take the texts for the status and the input source of a session from the text catalogue.

Priority: S (Should) · Milestone: M8 · Ref: 17 §4

#### Scenario: Custom target
- **WHEN** a session used the custom target "Club 25 m", and the user deleted this target later
- **THEN** the list shows "Club 25 m" for the session, and the search "club" finds it

#### Scenario: Damaged copy
- **WHEN** the stored copy of the target of one session is damaged
- **THEN** the list shows the id of the target for this session, and all other sessions do not change
