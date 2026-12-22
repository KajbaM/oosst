## MODIFIED Requirements

### Requirement: NFR-USA-004 WCAG 2.1 AA contrast
The UI SHALL meet the WCAG 2.1 AA contrast: a text colour has a contrast of at least 4.5:1 to its background in the dark and the light theme. The border of an input, a select or a text area SHALL have a contrast of at least 3:1 to the field and to the background around it. A colour-vision-safe palette (`display.palette` `cvd_safe`, the Okabe–Ito colours without black) SHALL be available for every colour-coded visualisation.

Priority: S (Should) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the test computes the WCAG contrast of the text token of each CSS rule on the background token of the same rule, or on `--n-10-3`, `--panel`, `--surface` and `--surface-raised` when the rule has no background, in the dark and the light theme (`web/src/themeTokens.test.ts`)
- **THEN** each ratio is at least 4.5:1

#### Scenario: The rendered text of the main views
- **WHEN** the test opens Live, Coach, History, Diagnostics, each settings group and each tool in the dark and the light theme, and reads the colour and the background of each visible text that is not in a disabled control (`web/e2e/contrast.spec.ts`)
- **THEN** each ratio is at least 4.5:1, or 3:1 for text of 24 px or more and for bold text of 18.66 px or more, and each text on a canvas has a background of its own

#### Scenario: The safe palette colours every trace colour mode
- **WHEN** the core styles a trace with `cvd_safe` in the time (preset and custom), score, group and speed colour modes (`crates/oosst-core/src/display_palette_tests.rs`, `crates/oosst-core/src/time_colors.rs`)
- **THEN** each segment, legend and gradient colour is one of the 7 `CVD_PALETTE` colours, the 5 preset time colours stay 5 different colours, and `#00ffff` changes to `#56b4e9`

#### Scenario: The user selects the safe palette
- **WHEN** the user sets "Trace palette" to `cvd_safe` with a custom interval preset that has a cyan interval (`web/e2e/ui.spec.ts` E2E-17, `web/src/TraceColorEditor.test.ts`)
- **THEN** each trace colour is one of the 7 palette colours, no cyan pixel is drawn, the interval editor offers only the 7 palette colours, and the editor shows the "nearest safe color" help text

#### Scenario: The borders of the fields
- **WHEN** the test opens Live, the New session form, Coach, History, Diagnostics, each settings group and each tool in the dark and the light theme, and reads the border of each visible select, text area and text or number input that is not disabled (`web/e2e/contrast.spec.ts`)
- **THEN** each border is at least 1 px wide and has a contrast of at least 3:1 to the field and to the background around the field, and no component style sheet sets another border colour (`web/src/themeTokens.test.ts`)

#### Scenario: The History overlay uses the safe palette
- **WHEN** the user shows all traces of a session with 4 shots in History (`web/e2e/traceOverlay.spec.ts`)
- **THEN** the legend shows the first 4 colours of `CVD_PALETTE` in their order, and the canvas has pixels of each of the 4 colours
