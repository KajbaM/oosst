## MODIFIED Requirements

### Requirement: FR-UI-006 Dark and light themes
The UI SHALL have a dark theme and a light theme with the same semantics, with every colour of the style sheets defined once as a design token, with no text smaller than 11 px, and SHALL keep the colour-vision-safe trace palette.

Priority: S (Should) · Milestone: M8 · Ref: 13 §12 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Theme select
- **WHEN** the user selects "Light" in the Theme select of the top bar
- **THEN** the root element has `data-theme="light"`, the page background and the text use the light token values, and the choice is stored in `oosst.v1.view.ui.theme` for this browser only

#### Scenario: Default theme
- **WHEN** a browser has no stored theme or a stored value that is not valid
- **THEN** the UI uses the schema default of `display.theme`

#### Scenario: Tokens in one file
- **WHEN** a style sheet other than `web/src/theme.css` contains a colour literal
- **THEN** the token check of the web tests fails

#### Scenario: Charts follow the theme
- **WHEN** the theme changes
- **THEN** the axes and grid lines of the charts use the colours of the new theme

#### Scenario: Target canvas and palette
- **WHEN** the light theme is on
- **THEN** the target canvas keeps the target-paper colours, and the colour-vision-safe palette (`display.palette`) still changes the trace colours

#### Scenario: One overlay shadow
- **WHEN** a style sheet other than `web/src/theme.css` has a `box-shadow` that is not `inset` and not `var(--shadow-overlay)` or `var(--shadow-overlay-up)`
- **THEN** the token check of the web tests fails, and the light theme defines `--shadow-overlay` with a dark colour

#### Scenario: Text size floor
- **WHEN** a style sheet, a chart axis or a shot marker sets a text size smaller than 11 px
- **THEN** the token check of the web tests fails

#### Scenario: Colours of the charts
- **WHEN** the user changes the theme while the Live graphs show a trace (`web/e2e/ui.spec.ts`, `web/src/themeTokens.test.ts`)
- **THEN** the lines have the colours of the legend in the new theme, and each chart series has a contrast of 3:1 or more to the page and the panels in both themes
