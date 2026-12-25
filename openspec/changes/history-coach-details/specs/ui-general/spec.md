## MODIFIED Requirements

### Requirement: FR-UI-009 One control style
Each button, text or number input and select of the UI SHALL use the control height, font, padding and border of the design tokens. Controls in one row SHALL align on one line. A disabled control SHALL look different from a control in use. A table SHALL scroll inside its panel and SHALL clip no text.

Priority: S (Should) · Milestone: M9 · Ref: 13 §12

#### Scenario: Same height and font
- **WHEN** the control test opens Live, Coach, each Settings page, History and Tools at 1280×800 (`web/e2e/controlStyle.spec.ts`)
- **THEN** each visible button, input and select has the height of `--control-height` ± 1 px and the font family and size of the control tokens, and no select uses the browser font

#### Scenario: History action row
- **WHEN** the user opens a saved session in History (`web/e2e/controlStyle.spec.ts`)
- **THEN** Shot group, the shot delay input with the unit µs, Apply delay, Export and Delete session are in one row, have the same height, and their top edges are within 1 px

#### Scenario: No clipped tables
- **WHEN** the History session page shows the series table of a session with 13 series at 1280×800 and at 820×1180 (`web/e2e/controlStyle.spec.ts`)
- **THEN** each header and cell text is complete, for example "MPI X", or the table scrolls inside its panel; the page has no horizontal scroll

#### Scenario: Style check
- **WHEN** a style sheet other than `web/src/theme.css` sets a height, a font size or a font family on a button, an input or a select with a literal value
- **THEN** the style check of the web tests fails

#### Scenario: Disabled controls
- **WHEN** the user opens Settings → Library, where Make current and Delete of the current equipment profile are disabled (`web/e2e/controlStyle.spec.ts`)
- **THEN** both buttons have the opacity 0.5 and the `not-allowed` cursor, and the enabled Edit button has the opacity 1

#### Scenario: Colour of the check boxes
- **WHEN** the control test opens Live, Coach, each Settings page, History and Tools (`web/e2e/controlStyle.spec.ts`)
- **THEN** each check box and each radio button has the accent colour of the theme

#### Scenario: Controls of the History charts
- **WHEN** the user opens a session in History (`web/e2e/analysisCharts.spec.ts`)
- **THEN** each label in Charts, Scope graphs and Compare sessions has the font size of its select box and a space of 6 px or more before it
