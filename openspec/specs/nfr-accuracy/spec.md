# Nfr Accuracy Specification

## Purpose
Requirements for nfr accuracy. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: NFR-ACC-001 Shot-time error after A/V calibration
The system SHALL satisfy this requirement: Shot-time error after A/V calibration: **p95 ≤ 3 ms** against ground truth (synthetic and golden datasets).

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-ACC-002 Detection accuracy per 08-vision-pipeline.md §10 (for example ≤ 0.03…
The system SHALL satisfy this requirement: Detection accuracy per `08-vision-pipeline.md` §10 (for example ≤ 0.03 px RMS for full circles).

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-ACC-003 The system works over the setup range of 60–250 px black-circle…
The system SHALL satisfy this requirement: The system works over the setup range of 60–250 px black-circle diameter and warns outside it.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-ACC-004 Scoring is exactly equal to the test vectors…
The system SHALL satisfy this requirement: Scoring is exactly equal to the test vectors (`07-targets-and-scoring.md`, Appendix B).

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-ACC-005 Phase timers accurate to ±10 ms over 90 minutes
The system SHALL satisfy this requirement: Phase timers accurate to ±10 ms over 90 minutes.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-ACC-006 Shot detection, own shots (golden datasets, clean conditions)
The system SHALL satisfy this requirement: Shot detection, own shots (golden datasets, clean conditions): recall ≥ 99 %. Handling-noise false accepts ≤ 1 %.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-ACC-007 Neighbour-shot rejection (live .22 with G7 on)
The system SHALL satisfy this requirement: Neighbour-shot rejection (live .22 with G7 on): ≥ 95 %. (Air and dry fire with G4–G6: ≥ 80 %, best effort.)

Priority: S (Should) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above
