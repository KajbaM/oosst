## MODIFIED Requirements

### Requirement: NFR-USA-008 In-app help is available offline
Each main view SHALL have a Help link that opens its user guide page. The station SHALL serve the guide from the binary, with no outbound network call (A14). The address `/help/` SHALL open the first page of the guide.

Priority: S (Should) · Milestone: M9 · Ref: 13 §1 · Origin: project owner request, 2026-11-20

#### Scenario: Help link
- **WHEN** the user selects Help in the Calibration view
- **THEN** the browser opens `/help/setup/calibration.html` from the station, with no network access needed

#### Scenario: Address without a page name
- **WHEN** the user opens `/help` or `/help/`
- **THEN** the station redirects the browser to `/help/index.html`
