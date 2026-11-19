# Settings Specification

## Purpose
Requirements for settings. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: FR-SET-001 Settings UI validated by the served JSON Schema
The system SHALL satisfy this requirement: Settings UI validated by the served JSON Schema. Every key wired (coverage test).

Priority: M (Must) · Milestone: M5–M9 · Ref: 14 §6, 19 §6 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Every setting is wired
- **WHEN** the settings coverage test runs
- **THEN** each key in the served settings schema has a UI control or a documented exemption, and the test fails for a key with neither

### Requirement: FR-SET-002 Camera page with dynamic controls (slider + number +…
The system SHALL satisfy this requirement: Camera page with dynamic controls (slider + number + min/max/default/current + reset).

Priority: M (Must) · Milestone: M6 · Ref: 13 §7.1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-SET-003 Microphone page (meter, thresholds, gates, fingerprint, event log, A/V)
The system SHALL satisfy this requirement: Microphone page (meter, thresholds, gates, fingerprint, event log, A/V).

Priority: M (Must) · Milestone: M6 · Ref: 13 §7.2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-SET-004 Detection page (methods, fusion, parameters, debug preview, stats)
The system SHALL satisfy this requirement: Detection page (methods, fusion, parameters, debug preview, stats).

Priority: M (Must) · Milestone: M6 · Ref: 13 §7.3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: D2 and D3 parameters are editable
- **WHEN** the user changes a D2 or D3 parameter in Settings, Detection
- **THEN** the station validates it against the settings schema range, applies it on the next frame and the page shows the read-back value

#### Scenario: Debug preview overlay
- **WHEN** the user selects a debug view mode on the Detection page
- **THEN** the preview shows the matching debug overlay from the station debug channel

### Requirement: FR-SET-005 Calibration page (profiles, versions, wizard, manual edit)
The system SHALL satisfy this requirement: Calibration page (profiles, versions, wizard, manual edit).

Priority: M (Must) · Milestone: M6 · Ref: 13 §7.4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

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
