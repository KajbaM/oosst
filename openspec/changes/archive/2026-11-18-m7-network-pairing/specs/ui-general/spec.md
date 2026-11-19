## MODIFIED Requirements

### Requirement: FR-UI-001 Top bar and footer contents with warning thresholds
The system SHALL satisfy this requirement: Top bar and footer contents with warning thresholds.

Priority: M (Must) · Milestone: M5 · Ref: 13 §2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Role badge
- **WHEN** a client connects
- **THEN** the top bar shows the connection status and the role badge `owner`, `coach` or `viewer` from `welcome.data.role`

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
