# Metrics Specification

## Purpose
Requirements for metrics. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: FR-MET-001 SCATT per-shot metrics
The system SHALL satisfy this requirement: SCATT per-shot metrics: T, 10.0, 10a0, S1, S2, DA, L (and the others listed in `11` §2).

Priority: M (Must) · Milestone: M1/M8 · Ref: 11 §2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-MET-004 Group statistics (MPI, ES, MR, R50, SD x/y, minimum enclosing circle)…
The system SHALL satisfy this requirement: Group statistics (MPI, ES, MR, R50, SD x/y, minimum enclosing circle) for any scope.

Priority: M (Must) · Milestone: M1 · Ref: 11 §4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Trace group values in the UI
- **WHEN** the user opens session statistics
- **THEN** the UI shows the trace group values from the core for the selected scope

### Requirement: FR-MET-009 Metric registry (key, name, unit, format, help) driving UI columns…
The system SHALL satisfy this requirement: Metric registry (key, name, unit, format, help) driving UI columns and charts without code changes.

Priority: M (Must) · Milestone: M1 · Ref: 18 §5 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above
