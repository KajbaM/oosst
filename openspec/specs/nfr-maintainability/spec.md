# Nfr Maintainability Specification

## Purpose
Requirements for nfr maintainability. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: NFR-MAIN-001 All domain logic lives in oosst-core (pure, deterministic, no unsafe)
The system SHALL satisfy this requirement: All domain logic lives in `oosst-core` (pure, deterministic, no `unsafe`). Adapters contain no domain rules.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-MAIN-002 Line coverage of oosst-core ≥ 85 %
The system SHALL satisfy this requirement: Line coverage of `oosst-core` ≥ 85 %. Every FR covered by a test (`19-testing-and-quality.md` §5).

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-MAIN-003 Defaults defined once (settings schema)
The system SHALL satisfy this requirement: Defaults defined once (settings schema). No duplicated constants in UI code.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Defaults defined once
- **WHEN** the display, analysis or camera settings need a default value
- **THEN** the value comes from the core settings schema, and no other struct defines the same default

### Requirement: NFR-MAIN-004 CI on Windows and Linux runs every gate on every pull request
The system SHALL satisfy this requirement: CI on Windows and Linux runs every gate on every pull request.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-MAIN-005 The spec in /docs is updated in the same pull request as the…
The system SHALL satisfy this requirement: The spec in `/docs` is updated in the same pull request as the behaviour change.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-MAIN-006 Recomputation is deterministic
The system SHALL satisfy this requirement: Recomputation is deterministic: the same inputs and core version give identical derived data on all platforms (native and WASM), following the determinism rules in `14` §1, principle 8.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above
