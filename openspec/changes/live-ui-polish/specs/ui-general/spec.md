## MODIFIED Requirements

### Requirement: FR-UI-003 Configurable keyboard shortcuts and a help overlay
The system SHALL satisfy this requirement: Configurable keyboard shortcuts and a help overlay.

Priority: M (Must) · Milestone: M5 · Ref: 13 §5.1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Full-screen shortcut
- **WHEN** the user presses F11
- **THEN** the UI toggles full screen, and the help overlay lists the binding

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
