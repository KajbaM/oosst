## MODIFIED Requirements

### Requirement: NFR-SEC-001 The station binds to localhost by default
The station SHALL listen as FR-NET-001 specifies: on `127.0.0.1` only while `network.lan_enabled` is false, which is the default. LAN access SHALL be opt-in. A remote client SHALL pair to get a token with the role `coach` or `viewer`, and SHALL never get the role `owner`.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station starts with the default settings
- **THEN** `network.lan_enabled` is false, and the station listens on `127.0.0.1` only

#### Scenario: LAN access needs pairing
- **WHEN** the station starts with `network.lan_enabled` true, and a remote client without a token calls the API
- **THEN** the station listens on `0.0.0.0`, refuses the API call with 401, and gives the remote client access only to the UI files and the pairing endpoints

#### Scenario: Roles of remote clients
- **WHEN** a client from a non-loopback address connects with a valid client token
- **THEN** it gets the role of its token (`coach` or `viewer`), and only a loopback client gets the role `owner`
