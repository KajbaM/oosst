## MODIFIED Requirements

### Requirement: FR-TRK-001 Aiming state machine NO_TARGET / TRACKING / HOLD_LOST
The system SHALL satisfy this requirement: Aiming state machine NO_TARGET / TRACKING / HOLD_LOST.

Priority: M (Must) · Milestone: M2 · Ref: 08 §7 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Rejected samples reach the aiming state machine
- **WHEN** the tracker rejects camera samples for acq_frames consecutive frames during TRACKING
- **THEN** the session actor receives each rejected sample with its reject reason and the aiming state changes to HOLD_LOST without a timeout
