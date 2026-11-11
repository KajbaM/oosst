# Data Storage Specification

## Purpose
Requirements for data storage. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: FR-DATA-001 SQLite library with versioned schema and tested migrations
The system SHALL satisfy this requirement: SQLite library with versioned schema and tested migrations.

Priority: M (Must) · Milestone: M4 · Ref: 16 §4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-DATA-002 Continuous persistence
The system SHALL satisfy this requirement: Continuous persistence: shots immediately, streams ≤ 1 s.

Priority: M (Must) · Milestone: M4 · Ref: 16 §1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-DATA-003 Stream kinds aim.v1, audio.env.v1 and sys.perf.v1 stored in chunks
The system SHALL satisfy this requirement: Stream kinds `aim.v1`, `audio.env.v1` and `sys.perf.v1` stored in chunks.

Priority: M (Must) · Milestone: M4 · Ref: 16 §5 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-DATA-007 Recompute job for derived data, with a version stamp
The system SHALL satisfy this requirement: Recompute job for derived data, with a version stamp.

Priority: M (Must) · Milestone: M6 · Ref: 16 §6 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-DATA-009 record-raw and replay tools for datasets
The system SHALL satisfy this requirement: `record-raw` and `replay` tools for datasets.

Priority: M (Must) · Milestone: M6 · Ref: 19 §3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above
