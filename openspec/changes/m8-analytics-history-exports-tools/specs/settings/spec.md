## ADDED Requirements

### Requirement: FR-SET-006 Scoring, metrics, trace and display pages
The system SHALL satisfy this requirement: Scoring, metrics, trace and display pages.

Priority: M (Must) · Milestone: M8 · Ref: 13 §7.4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Metrics settings form
- **WHEN** the user opens the Settings page
- **THEN** the "Metrics" form has a control for each `metrics.*` key with the schema range, and Apply stores the values in the app settings for the next session and the History recompute

#### Scenario: Analysis settings reach History
- **WHEN** the user sets `analysis.min_n_correlation` to 3 on the Settings page
- **THEN** the History correlation chart draws the regression line for a scope of 3 shots without a reload

#### Scenario: Trace and display page
- **WHEN** the user opens the trace and display settings
- **THEN** the page has the theme, the shot marker and the trace heading controls (open: `m8-display-page`)

### Requirement: FR-SET-009 Data page (location, backups, export/import, delete)
The system SHALL satisfy this requirement: Data page (location, backups, export/import, delete).

Priority: M (Must) · Milestone: M8 · Ref: 16 §7–8 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above
