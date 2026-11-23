# Nfr Security Specification

## Purpose
Requirements for nfr security. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: NFR-SEC-001 The station binds to localhost by default
The station SHALL listen on `127.0.0.1` only while `network.lan_enabled` is false, which is the default. LAN access SHALL be opt-in. A remote client SHALL pair to get a token with the role `coach` or `viewer`, and SHALL never get the role `owner`.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station starts with the default settings
- **THEN** `network.lan_enabled` is false, and the station listens on `127.0.0.1` only

#### Scenario: LAN access needs pairing
- **WHEN** the station starts with `network.lan_enabled` true, and a remote client without a token calls the API
- **THEN** the station listens on `0.0.0.0`, refuses the API call with 401, and gives the remote client access only to the UI files and the pairing endpoints

#### Scenario: Roles of remote clients
- **WHEN** a client from a non-loopback address connects with a valid client token
- **THEN** it gets the role of its token (`coach` or `viewer`), and only a loopback client gets the role `owner`

### Requirement: NFR-SEC-002 No outbound network traffic
The product SHALL open no outbound network connection. It SHALL send no telemetry and SHALL have no update check. The only packets that the station sends without a request are the mDNS advertisements while LAN access and mDNS are on.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station runs
- **THEN** it only answers requests on its listening socket, the workspace links no HTTP client crate, and the UI sends each request to a relative path of the station

#### Scenario: mDNS only when enabled
- **WHEN** `network.lan_enabled` is false or `network.mdns` is false
- **THEN** the station does not open the mDNS responder and sends no mDNS packets

#### Scenario: Help works offline
- **WHEN** the user selects a Help link
- **THEN** the station serves the user guide from the binary at `/help/`, and the links of the guide work without a network connection

### Requirement: NFR-SEC-003 All API inputs are validated (schemas)
The system SHALL satisfy this requirement: All API inputs are validated (schemas). No user-supplied file paths. Strict CSP.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-SEC-004 Client tokens are stored hashed and can be revoked
The station SHALL store only the SHA-256 hash of each client token, and SHALL refuse a token at once after the owner revokes the client.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a remote client pairs with the correct PIN and gets a client token
- **THEN** the `paired_client` row has `token_hash` equal to the SHA-256 of the token, and no file of the library contains the token text

#### Scenario: Revoke
- **WHEN** the owner calls `DELETE /api/v1/pairing/clients/{client_id}`
- **THEN** the station deletes the row, closes each open socket of that client with `error` `revoked`, refuses the token as bearer token, as cookie and on a WebSocket upgrade with 401, and the other paired clients keep their access

### Requirement: NFR-SEC-005 Dependency vulnerability and licence audit in CI
The system SHALL satisfy this requirement: Dependency vulnerability and licence audit in CI.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-SEC-006 Physiological data (future) is excluded from exports unless the user…
The system SHALL satisfy this requirement: Physiological data (future) is excluded from exports unless the user opts in.

Priority: S (Should) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above
