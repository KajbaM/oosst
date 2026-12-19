## MODIFIED Requirements

### Requirement: NFR-SEC-002 No outbound network traffic
The product SHALL open no network connection to the internet. It SHALL send no telemetry and SHALL have no update check. A station SHALL open no outbound network connection; the only packets that a station sends without a request are the mDNS advertisements while LAN access and mDNS are on. A hub (`--hub`, FR-HUB-001) SHALL open connections only to the stations that it found with mDNS or that the user added, and only to a loopback, private or link-local address.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`; hub part: project owner request, 2026-12-15 (`multi-station-hub`, ADR-023)

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station runs without `--hub`
- **THEN** it only answers requests on its listening socket, it opens no client connection, and the UI sends each request to a relative path of the station

#### Scenario: mDNS only when enabled
- **WHEN** `network.lan_enabled` is false or `network.mdns` is false
- **THEN** the station does not open the mDNS responder and sends no mDNS packets

#### Scenario: Help works offline
- **WHEN** the user selects a Help link
- **THEN** the station serves the user guide from the binary at `/help/`, and the links of the guide work without a network connection

#### Scenario: Hub connects only to local stations
- **WHEN** the user adds the station address `http://203.0.113.5:8080/` on the hub
- **THEN** the hub refuses the address with `invalid_args`, opens no connection to it, and counts and logs the refusal

#### Scenario: Hub client code only in hub mode
- **WHEN** the station runs without `--hub`
- **THEN** the station starts no hub discovery and no hub connection task, and the hub client code opens no socket
