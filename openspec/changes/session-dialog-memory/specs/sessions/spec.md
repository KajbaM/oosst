## ADDED Requirements

### Requirement: FR-SES-012 The New session dialog remembers the last session
The New session dialog SHALL start with the session name, the target, the preset, the shooter and the discipline of the last session that this browser created. A choice that does not exist any more SHALL have its usual start value. The notes, the tags and the conditions SHALL be empty.

Priority: S (Should) · Milestone: M8 · Ref: 13 §4

#### Scenario: Reload of the page
- **WHEN** the user creates a session with a shooter, the discipline 10 m air rifle, a drill preset and a session name, another client creates a session with another target, and the user loads the page again (`web/e2e/live.spec.ts`)
- **THEN** the dialog has the five choices of the user, the input source Camera and empty notes

#### Scenario: Archived shooter
- **WHEN** a client archives the shooter of the last session (`web/e2e/live.spec.ts`)
- **THEN** the dialog has no shooter selected and keeps the other choices

#### Scenario: New default preset
- **WHEN** the setting "Default session preset" changes after the last session (`web/src/sessionMemory.test.ts`)
- **THEN** the dialog starts with the new default preset
