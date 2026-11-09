# Replay Specification

## Purpose
Requirements for replay. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: FR-REP-001 Session selection
The system SHALL satisfy this requirement: Session selection: locked to the running session by default, with a browse switch; otherwise any session.

Priority: M (Must) · Milestone: M5 · Ref: 13 §6 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-REP-002 Shot replay
The system SHALL satisfy this requirement: Shot replay: ghost plus progressive trace, transport (±sample, ±100 ms, jump to shot), speeds 0.1–4×, loop window, colour modes.

Priority: M (Must) · Milestone: M5 · Ref: 13 §6.1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above
