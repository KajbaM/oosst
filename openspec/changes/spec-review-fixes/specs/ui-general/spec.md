## MODIFIED Requirements

### Requirement: FR-UI-005 Complete i18n catalogue for English
The UI SHALL take each user-visible string from the `en` catalogue in `web/src/i18n.ts`, with no hard-coded string in the components. NFR-I18N-001 gives the full catalogue rules.

Priority: M (Must) · Milestone: M5 · Ref: NFR-I18N · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the catalogue key test runs
- **THEN** the catalogue has a message for each literal key that the code asks for, at least one message for each key prefix made from data, and no empty message

#### Scenario: Every visible string comes from the catalogue
- **WHEN** the i18n check scans the web source
- **THEN** it finds no user-visible string literal outside the `en` catalogue, and the check fails for a new inline string

#### Scenario: Missing key is visible
- **WHEN** a component asks for a key that the catalogue does not have
- **THEN** a unit test fails, and the UI never shows an empty string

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
