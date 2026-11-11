# Nfr Reliability Specification

## Purpose
Requirements for nfr reliability. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: NFR-REL-001 No accepted shot is ever lost on crash or power loss after…
The system SHALL satisfy this requirement: **No accepted shot is ever lost** on crash or power loss after `shot.created` is sent. Trace loss ≤ 1 s.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-REL-002 A 2-hour soak at 250 fps with 2 clients shows no degradation…
The system SHALL satisfy this requirement: A 2-hour soak at 250 fps with 2 clients shows no degradation (`19-testing-and-quality.md` §2.7).

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-REL-003 Camera and microphone disconnects are detected within 1 s
The system SHALL satisfy this requirement: Camera and microphone disconnects are detected within 1 s. Recovery is automatic on reconnect, with controls re-applied.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-REL-004 A slow or disconnected client never affects the pipeline or other…
The system SHALL satisfy this requirement: A slow or disconnected client never affects the pipeline or other clients. Gaps are always explicit.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-REL-005 Corrupted or incompatible imports are rejected with a clear message,…
The system SHALL satisfy this requirement: Corrupted or incompatible imports are rejected with a clear message, without partial writes (transactional import).

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-REL-006 Automatic daily database backup (7 kept)
The system SHALL satisfy this requirement: Automatic daily database backup (7 kept). Restore works through the UI.

Priority: S (Should) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above
