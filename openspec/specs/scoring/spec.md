# Scoring Specification

## Purpose
Requirements for scoring. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: FR-SCO-001 Load and validate target definitions (built-in JSON plus custom)
The system SHALL satisfy this requirement: Load and validate target definitions (built-in JSON plus custom).

Priority: M (Must) · Milestone: M1 · Ref: 07 §3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-SCO-002 Integer scoring with outward/inward gauging in integer µm
The system SHALL satisfy this requirement: Integer scoring with outward/inward gauging in integer µm.

Priority: M (Must) · Milestone: M1 · Ref: 07 §4.1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-SCO-003 Decimal scoring (linear and per-band models), truncated and capped
The system SHALL satisfy this requirement: Decimal scoring (linear and per-band models), truncated and capped.

Priority: M (Must) · Milestone: M1 · Ref: 07 §4.2–4.3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-SCO-004 Inner-ten rules touch, shot_out and decimal_threshold
The system SHALL satisfy this requirement: Inner-ten rules touch, shot_out and decimal_threshold.

Priority: M (Must) · Milestone: M1 · Ref: 07 §4.4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-SCO-005 Integer and decimal totals per kind, series, phase and session…
The system SHALL satisfy this requirement: Integer and decimal totals per kind, series, phase and session (integer tenths).

Priority: M (Must) · Milestone: M1 · Ref: 07 §4.5 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-SCO-006 Projectile-diameter override per discipline or equipment (for example…
The system SHALL satisfy this requirement: Projectile-diameter override per discipline or equipment (for example centre fire).

Priority: M (Must) · Milestone: M1 · Ref: 07 §4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Discipline projectile is used
- **WHEN** a session uses a discipline with a projectile diameter and no override
- **THEN** shots are scored with the discipline projectile diameter

#### Scenario: Override order
- **WHEN** a session override and an equipment override both exist
- **THEN** the session override wins over the equipment override, and the equipment override wins over the discipline value

### Requirement: FR-SCO-009 Automatic rescoring after recalibration or scoring-model change
The system SHALL satisfy this requirement: Automatic rescoring after recalibration or scoring-model change.

Priority: M (Must) · Milestone: M6 · Ref: 12 §4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-SCO-010 Both integer and decimal values stored for every shot
The system SHALL satisfy this requirement: Both integer and decimal values stored for every shot. Display mode per client.

Priority: M (Must) · Milestone: M1 · Ref: 07 §1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-SCO-008 Custom target editor with validation and live preview
The system SHALL let the user make, change, delete, import and export custom targets in an editor that validates each change with the core and shows a live preview. Built-in targets SHALL stay read-only; the user copies a built-in target to change it.

Priority: S (Should) · Milestone: M8 · Ref: 13 §7.4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Copy a built-in target
- **WHEN** the user selects Copy on the 10 m Air Pistol row, enters the name "Club pistol" and saves
- **THEN** the list has a custom row "Club pistol", and the New session dialog offers it as a target

#### Scenario: Validation and preview
- **WHEN** the user enters a black diameter of 0 mm in the editor
- **THEN** the editor shows the core message, Save is disabled, and the preview draws the last valid document

#### Scenario: Edit a custom target
- **WHEN** the user changes a ring diameter of a custom target and saves
- **THEN** the station stores the document with the next version, and the preview of the row shows the new ring

#### Scenario: Delete, import and export
- **WHEN** the user exports a custom target, deletes it after the confirmation, and imports the exported file
- **THEN** the export is the document as `<id>.json`, the delete removes the row, and the import adds a custom row with a new id

#### Scenario: Station refusal
- **WHEN** the station refuses a save (for example, the open session uses the target)
- **THEN** the editor shows the station message and keeps the edits
