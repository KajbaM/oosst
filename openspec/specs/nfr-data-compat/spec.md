# Nfr Data Compat Specification

## Purpose
Requirements for nfr data compat. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: NFR-DATA-001 Schema versioned (user_version)
The system SHALL satisfy this requirement: Schema versioned (`user_version`). Forward-only migrations, each tested with fixture databases from every previous release.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-DATA-002 Within a major version, newer apps read older .oosst files
The system SHALL satisfy this requirement: Within a major version, newer apps read older `.oosst` files. Older apps reject newer files with a clear message.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-DATA-003 Storage ≤ 50 MB per 90-minute session with default settings
The system SHALL satisfy this requirement: Storage ≤ 50 MB per 90-minute session with default settings.

Priority: S (Should) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above
