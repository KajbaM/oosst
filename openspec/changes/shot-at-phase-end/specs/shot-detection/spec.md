## MODIFIED Requirements

### Requirement: FR-SHOT-011 Promote a rejected event to a shot
A client SHALL promote a rejected sound event to a shot, and SHALL reject an accepted shot. Each action SHALL write an audit entry. A restore SHALL never make a second shot.

Priority: M (Must) · Milestone: M7 · Ref: 09 §5.3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Promote
- **WHEN** a client runs `shot.promote` with the id of a rejected sound event
- **THEN** the engine creates a shot at the event time and aim, the shot has source `promoted`, and the audit log has a `promote` entry

#### Scenario: Reject an accepted shot
- **WHEN** a client rejects the shot of an accepted sound event
- **THEN** the shot is soft-deleted with an audit entry, and the sound event gets decision `rejected` with reason `manual_reject`

#### Scenario: Restore a rejected shot
- **WHEN** a client restores the shot of a `manual_reject` event, or promotes that event
- **THEN** the shot is valid again, no second shot exists, and the sound event gets decision `accepted` without a reason

#### Scenario: Promote after the end of the session
- **WHEN** a client promotes a rejected sound event of the ended session in Live, and the event time is before the end
- **THEN** the engine creates the shot at the event time, on the target of the phase at that time
