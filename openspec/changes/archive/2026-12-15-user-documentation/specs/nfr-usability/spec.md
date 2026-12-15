## ADDED Requirements

### Requirement: NFR-USA-007 User guide for non-technical users
The release SHALL include a user guide with a quick start, install pages per supported OS, hardware and setup pages, use pages for each main view, troubleshooting, FAQ, glossary and safety, written in ASD-STE100 for shooters and coaches without technical knowledge.

Priority: M (Must) · Milestone: M9 · Ref: 20 M9 · Origin: project owner request, 2026-11-20

#### Scenario: Quick start
- **WHEN** a new user with a supported camera and microphone follows `docs/user/quick-start.md`
- **THEN** they get a scored shot without other help, and each step has one action and its expected result

#### Scenario: Troubleshooting
- **WHEN** no shots are detected
- **THEN** the troubleshooting page has that symptom with its causes and fixes in order of likelihood

#### Scenario: Writing check
- **WHEN** a pull request changes a page in `docs/user/`
- **THEN** the page follows `docs/user/STYLE.md`, and the link check of CI finds no broken link

### Requirement: NFR-USA-008 In-app help is available offline
Each main view SHALL have a Help link that opens its user guide page. The station SHALL serve the guide from the binary, with no outbound network call (A14).

Priority: S (Should) · Milestone: M9 · Ref: 13 §1 · Origin: project owner request, 2026-11-20

#### Scenario: Help link
- **WHEN** the user selects Help in the Calibration view
- **THEN** the browser opens `/help/setup/calibration.html` from the station, with no network access needed
