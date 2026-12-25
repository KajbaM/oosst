## MODIFIED Requirements

### Requirement: FR-SET-006 Scoring, metrics, trace and display pages
The Settings page SHALL have the scoring and metrics settings, and the target view SHALL have the trace and display settings: the metric and analysis parameters, the shot marker, the trace heading and the theme.

Priority: M (Must) · Milestone: M8 · Ref: 13 §7.4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Metrics settings form
- **WHEN** the user opens the Settings page
- **THEN** the "Metrics" form has a control for each `metrics.*` key with the schema range, and Apply stores the values in the app settings for the next session, and the page says that a stored session keeps its metric settings (FR-MET-002)

#### Scenario: Analysis settings reach History
- **WHEN** the user sets `analysis.min_n_correlation` to 3 on the Settings page
- **THEN** the History correlation chart draws the regression line for a scope of 3 shots without a reload

#### Scenario: Shot marker and trace heading
- **WHEN** the user selects the fixed shot marker and a trace heading of 200 ms in the target display options
- **THEN** the shots have a fixed radius at every zoom, the newest 200 ms of the live trace have a double line width, and both values are stored for this browser

#### Scenario: Theme control
- **WHEN** the user selects the light theme in the top bar
- **THEN** the UI uses the light theme (FR-UI-006)

#### Scenario: Object setting of numbers
- **WHEN** the user sets "Speed weight" of the release quality weights to 3 in the Metrics form and selects Apply (`web/e2e/settingsEffect.spec.ts`, `web/src/settingFields.test.ts`)
- **THEN** the form shows nine number inputs with their schema defaults, the patch sets the whole `metrics.release_quality_weights` object with `v` 3, a part that is not a number is refused by the core validator, and Reset gives `v` 6 back
