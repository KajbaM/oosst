# Calibration Specification

## Purpose
Requirements for calibration. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: FR-CAL-001 Implement the complete detection → aim-point transform exactly as…
The system SHALL satisfy this requirement: Implement the complete detection → aim-point transform exactly as specified, once, in the core.

Priority: M (Must) · Milestone: M1 · Ref: 10 §4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-CAL-002 Orientation settings, and a wizard that auto-detects sign errors
The system SHALL satisfy this requirement: Orientation settings, and a wizard that auto-detects sign errors.

Priority: M (Must) · Milestone: M6 · Ref: 10 §3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-CAL-003 Image-quality assistant
The system SHALL satisfy this requirement: Image-quality assistant: sharpness, contrast, blur estimate, fps check.

Priority: S (Should) · Milestone: M6 · Ref: 10 §6.2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-CAL-004 Scale modes locked/auto/manual
The system SHALL satisfy this requirement: Scale modes locked/auto/manual. Scale-lock wizard step with a stability report.

Priority: M (Must) · Milestone: M6 · Ref: 10 §4.2, §6.3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-CAL-005 Roll wizard (PCA of a horizontal sweep, vertical verification)
The system SHALL satisfy this requirement: Roll wizard (PCA of a horizontal sweep, vertical verification).

Priority: S (Should) · Milestone: M6 · Ref: 10 §6.4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-CAL-006 A/V tap-test wizard (median/MAD, acceptance criteria)
The system SHALL satisfy this requirement: A/V tap-test wizard (median/MAD, acceptance criteria).

Priority: M (Must) · Milestone: M6 · Ref: 09 §6.2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-CAL-007 A calibration wizard chaining all steps, each also runnable individually
The system SHALL satisfy this requirement: A calibration wizard chaining all steps, each also runnable individually.

Priority: M (Must) · Milestone: M6 · Ref: 13 §7.5 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-CAL-010 MPI zeroing with N calibration shots (excluded from results)
The system SHALL satisfy this requirement: MPI zeroing with N calibration shots (excluded from results).

Priority: M (Must) · Milestone: M6 · Ref: 10 §6.6 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-CAL-011 Last-shot correction by clicking the true or desired position
The system SHALL satisfy this requirement: Last-shot correction by clicking the true or desired position.

Priority: M (Must) · Milestone: M5 · Ref: 10 §6.6 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-CAL-012 Manual nudge (configurable step) and numeric zero entry
The system SHALL satisfy this requirement: Manual nudge (configurable step) and numeric zero entry.

Priority: M (Must) · Milestone: M5 · Ref: 10 §6.6 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-CAL-014 Retroactive application scope
The system SHALL satisfy this requirement: Retroactive application scope: from now, current series, whole session. Recompute and audit.

Priority: M (Must) · Milestone: M6 · Ref: 10 §6.7 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-CAL-015 Calibration profiles per equipment × range setup, with immutable…
The system SHALL satisfy this requirement: Calibration profiles per equipment × range setup, with immutable versions and history.

Priority: M (Must) · Milestone: M6 · Ref: 10 §8–9 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-CAL-016 Warn when calibration is old (> 14 days), the target changed, or the…
The system SHALL satisfy this requirement: Warn when calibration is old (> 14 days), the target changed, or the scale is not locked.

Priority: S (Should) · Milestone: M6 · Ref: 13 §3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above
