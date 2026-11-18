# Tracking Specification

## Purpose
Requirements for tracking. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: FR-TRK-001 Aiming state machine NO_TARGET / TRACKING / HOLD_LOST
The system SHALL satisfy this requirement: Aiming state machine NO_TARGET / TRACKING / HOLD_LOST.

Priority: M (Must) · Milestone: M2 · Ref: 08 §7 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Rejected samples reach the aiming state machine
- **WHEN** the tracker rejects camera samples for acq_frames consecutive frames during TRACKING
- **THEN** the session actor receives each rejected sample with its reject reason and the aiming state changes to HOLD_LOST without a timeout

### Requirement: FR-TRK-002 Episode segmentation (start, end, consecutive shots)
The system SHALL satisfy this requirement: Episode segmentation (start, end, consecutive shots).

Priority: M (Must) · Milestone: M2 · Ref: 08 §7 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-TRK-003 Store non-shot episodes ≥ trace_min_duration_ms
The system SHALL satisfy this requirement: Store non-shot episodes ≥ `trace_min_duration_ms`. Count discarded ones.

Priority: M (Must) · Milestone: M4 · Ref: 08 §7 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-TRK-004 Record the post-shot (follow-through) window for every shot
The system SHALL satisfy this requirement: Record the post-shot (follow-through) window for every shot.

Priority: M (Must) · Milestone: M4 · Ref: 08 §7 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-TRK-005 Compute the tracking-quality ratio and show it in the footer
The system SHALL satisfy this requirement: Compute the tracking-quality ratio and show it in the footer.

Priority: M (Must) · Milestone: M5 · Ref: 08 §6.3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above
