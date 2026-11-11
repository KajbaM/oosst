# Nfr Security Specification

## Purpose
Requirements for nfr security. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: NFR-SEC-001 The station binds to localhost by default
The system SHALL satisfy this requirement: The station binds to localhost by default. LAN access is opt-in, with pairing and roles.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-SEC-002 No outbound network traffic
The system SHALL satisfy this requirement: No outbound network traffic: no telemetry, no update checks unless explicitly enabled.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-SEC-003 All API inputs are validated (schemas)
The system SHALL satisfy this requirement: All API inputs are validated (schemas). No user-supplied file paths. Strict CSP.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-SEC-004 Client tokens are stored hashed and can be revoked
The system SHALL satisfy this requirement: Client tokens are stored hashed and can be revoked.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-SEC-005 Dependency vulnerability and licence audit in CI
The system SHALL satisfy this requirement: Dependency vulnerability and licence audit in CI.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-SEC-006 Physiological data (future) is excluded from exports unless the user…
The system SHALL satisfy this requirement: Physiological data (future) is excluded from exports unless the user opts in.

Priority: S (Should) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above
