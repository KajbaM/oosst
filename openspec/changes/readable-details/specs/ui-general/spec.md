## MODIFIED Requirements

### Requirement: FR-UI-007 Responsive layouts
The UI SHALL have responsive layouts for a laptop (1366×768), for a tablet (Coach view in landscape and portrait, touch controls of 44 px or more, touch zoom) and for a phone viewer (390 px, one column).

Priority: M (Must) · Milestone: M7 · Ref: 13 §11 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Tablet coach layout
- **WHEN** the Coach view opens at 1024×768 or 1180×820, in landscape or portrait
- **THEN** all panels of the layout are usable without horizontal page scroll, and each touch control is at least 44 px

#### Scenario: Touch zoom
- **WHEN** the user pinches on the live target on a touch device
- **THEN** the target zooms and pans, and a double tap resets the zoom

#### Scenario: Phone viewer
- **WHEN** the UI opens at a phone width of 390 px
- **THEN** it shows the live target, the last shot and the shot table in one column

#### Scenario: Laptop
- **WHEN** the Live view opens at 1366×768
- **THEN** the target, the control metrics, the graphs, the shot log and the session controls fit the viewport without page scroll

#### Scenario: Top bar with a running session
- **WHEN** a session runs and the user opens History at 1366×768 (`web/e2e/responsive.spec.ts`)
- **THEN** the top bar shows the session status and keeps the height that it has in the Live view, and at 768 px, 1024 px and 1180 px width it needs two rows at most

#### Scenario: Live view of the owner on each screen size
- **WHEN** the owner opens the Live view of a running session at 1366×768, 1180×820, 1024×768, 768×1024 and 390×844 (`web/e2e/responsive.spec.ts`)
- **THEN** the page has no horizontal scroll, each metric tile and each view tab shows its full text, and the series totals and the loop panel stay on the screen

#### Scenario: Time labels of the graphs
- **WHEN** the Live graphs show an aiming trace (`web/e2e/ui.spec.ts`)
- **THEN** no time label is cut at the bottom or at the right side of a graph

#### Scenario: Actions of a long dialog
- **WHEN** the user opens the New session dialog at 1366×768 or at 390×844 (`web/e2e/responsive.spec.ts`)
- **THEN** "Create session" is in view without a scroll, the actions do not cover the field that has the focus, and an error of the request is in view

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
