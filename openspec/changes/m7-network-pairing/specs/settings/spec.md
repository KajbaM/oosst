## ADDED Requirements

### Requirement: FR-SET-008 Network page (LAN, URL/QR, pairing, clients, revoke, HTTPS)
The system SHALL satisfy this requirement: Network page (LAN, URL/QR, pairing, clients, revoke, HTTPS).

Priority: M (Must) · Milestone: M7 · Ref: 17 §2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Page content for the owner
- **WHEN** the owner opens Settings → Network
- **THEN** the page shows the LAN access toggle, the mDNS toggle, the URLs with a QR code, "Add device" with a role choice, and the paired clients with role, last seen, latency and Revoke

#### Scenario: Pairing from the page
- **WHEN** the owner presses "Add device" and chooses `viewer`
- **THEN** the page shows the PIN, the QR code and the remaining time, and it closes the pairing panel when a client pairs or the time ends

#### Scenario: Page for other roles
- **WHEN** a `coach` or `viewer` client opens Settings
- **THEN** the Network section is not shown

#### Scenario: HTTPS control
- **WHEN** FR-NET-007 is not implemented
- **THEN** the page shows no HTTPS control, because no control may exist without a working backend (A11)
