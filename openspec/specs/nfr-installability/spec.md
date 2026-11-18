# Nfr Installability Specification

## Purpose
Requirements for nfr installability. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: NFR-INST-001 One download per OS
The system SHALL satisfy this requirement: One download per OS. **No admin rights** needed for the portable variant. No runtime dependencies other than a browser.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-INST-002 Starting the app opens the UI in the default browser automatically
The system SHALL satisfy this requirement: Starting the app opens the UI in the default browser automatically. A clear console or tray message shows the URL.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Tray indicator
- **WHEN** the station runs on a Linux desktop with a status tray
- **THEN** a tray icon shows the station state and gives Open UI and Quit actions

### Requirement: NFR-INST-003 All data lives in one data directory (16-data-model-and-storage.md §2)
The system SHALL satisfy this requirement: All data lives in one data directory (`16-data-model-and-storage.md` §2). Portable mode keeps everything next to the executable.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-INST-004 Updates are manual (download new version)
The system SHALL satisfy this requirement: Updates are manual (download new version). DB migrations run automatically, with a backup taken first.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-INST-005 Linux
The system SHALL satisfy this requirement: Linux: a clear diagnostic when camera or audio permissions are missing (`video`/`audio` groups).

Priority: S (Should) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above
