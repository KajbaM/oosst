## MODIFIED Requirements

### Requirement: NFR-INST-002 Starting the app opens the UI in the default browser automatically
The system SHALL satisfy this requirement: Starting the app opens the UI in the default browser automatically. A clear console or tray message shows the URL.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Tray indicator
- **WHEN** the station runs on a Linux desktop with a status tray
- **THEN** a tray icon shows the station state and gives Open UI and Quit actions
