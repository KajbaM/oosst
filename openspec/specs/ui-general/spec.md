# Ui General Specification

## Purpose
Requirements for ui general. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: FR-UI-001 Top bar and footer contents with warning thresholds
The system SHALL satisfy this requirement: Top bar and footer contents with warning thresholds.

Priority: M (Must) · Milestone: M5 · Ref: 13 §2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Role badge
- **WHEN** a client connects
- **THEN** the top bar shows the connection status and the role badge `owner`, `coach` or `viewer` from `welcome.data.role`

### Requirement: FR-UI-002 Per-client view settings in localStorage
The system SHALL satisfy this requirement: Per-client view settings in localStorage.

Priority: M (Must) · Milestone: M5 · Ref: 13 §1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-UI-003 Configurable keyboard shortcuts and a help overlay
The system SHALL satisfy this requirement: Configurable keyboard shortcuts and a help overlay.

Priority: M (Must) · Milestone: M5 · Ref: 13 §5.1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Full-screen shortcut
- **WHEN** the user presses F11
- **THEN** the UI toggles full screen, and the help overlay lists the binding

### Requirement: FR-UI-004 Banners and toasts (devices, calibration, storage, version mismatch)
The system SHALL satisfy this requirement: Banners and toasts (devices, calibration, storage, version mismatch).

Priority: M (Must) · Milestone: M5 · Ref: 13 §2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Pairing toasts
- **WHEN** a client pairs, a pairing ends after 5 wrong PINs, or the owner revokes a client
- **THEN** the owner clients show a toast with the client name and the event

#### Scenario: Pairing events are private
- **WHEN** the station sends a pairing event on the `log` channel
- **THEN** only `owner` connections receive it, and each `coach` or `viewer` connection gets a `withheld` message with the same `seq` and no data

### Requirement: FR-UI-005 Complete i18n catalogue for English
The system SHALL satisfy this requirement: Complete i18n catalogue for English. No hard-coded strings.

Priority: M (Must) · Milestone: M5 · Ref: NFR-I18N · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Every visible string comes from the catalogue
- **WHEN** the i18n check scans the web source
- **THEN** it finds no user-visible string literal outside the `en` catalogue, and the check fails for a new inline string

#### Scenario: Missing key is visible
- **WHEN** a component asks for a key that the catalogue does not have
- **THEN** a unit test fails, and the UI never shows an empty string

### Requirement: FR-UI-007 Responsive layouts
The system SHALL satisfy this requirement: Responsive layouts: laptop, tablet, phone viewer.

Priority: M (Must) · Milestone: M7 · Ref: 13 §11 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Tablet coach layout
- **WHEN** the Coach view opens at 1024×768 or 1180×820, in landscape or portrait
- **THEN** all panels of the layout are usable without horizontal page scroll, and each touch control is at least 44 px

#### Scenario: Touch zoom
- **WHEN** the user pinches on the live target on a touch device
- **THEN** the target zooms and pans, and a double tap resets the zoom

#### Scenario: Phone viewer
- **WHEN** the UI opens at a phone width of 390 px
- **THEN** it shows the live target, the last shot and the shot list in one column

#### Scenario: Laptop
- **WHEN** the Live view opens at 1366×768
- **THEN** the target, the control metrics, the graphs, the shot log and the session controls fit the viewport without page scroll

### Requirement: FR-UI-006 Dark and light themes
The UI SHALL have a dark theme and a light theme with the same semantics, with every colour of the style sheets defined once as a design token, and SHALL keep the colour-vision-safe trace palette.

Priority: S (Should) · Milestone: M8 · Ref: 13 §12 · Origin: `oosst-spec/docs/04-functional-requirements.md`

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
