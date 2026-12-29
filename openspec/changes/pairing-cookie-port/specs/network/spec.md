## ADDED Requirements

### Requirement: FR-NET-015 Pairing with more than one station on a computer
A browser SHALL stay paired with each station and with the range hub when they run on one computer with different ports. A client that paired with an earlier version SHALL stay paired after an update.

Priority: M (Must) · Milestone: - · Ref: 17 §2 · Origin: change `pairing-cookie-port`, 2026-12-29

#### Scenario: Station and hub on one computer
- **WHEN** a tablet pairs with the station and then with the hub of the same computer (`crates/oosst-station/src/pairing_token_tests.rs`)
- **THEN** the station and the hub both accept the requests and the WebSocket of the tablet

#### Scenario: Cookie of another port
- **WHEN** a request has only the token cookie of another port
- **THEN** the station answers 401 `unauthorized`

#### Scenario: Update of the station
- **WHEN** a client sends the cookie `oosst_token` of an earlier version with a valid token
- **THEN** the station accepts the client with its stored role
