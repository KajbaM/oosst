# Network Specification

## Purpose
Requirements for network. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: FR-NET-002 WebSocket protocol with per-client sequence-numbered channels, replay…
The system SHALL satisfy this requirement: WebSocket protocol with per-client sequence-numbered channels, replay buffers and explicit gaps.

Priority: M (Must) · Milestone: M4 · Ref: 17 §3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Commands over WebSocket
- **WHEN** a client sends cmd session.pause with an id
- **THEN** the station runs the command through the session actor and answers ack with the same id and ok true

#### Scenario: Unknown command
- **WHEN** a client sends cmd with an unknown name
- **THEN** the station answers ack with ok false and error.code unknown_command, and the socket stays open

### Requirement: FR-NET-009 Origin check on WebSocket upgrades and state-changing requests
The system SHALL satisfy this requirement: `Origin` check on WebSocket upgrades and state-changing requests; `Host` header validation (DNS-rebinding protection).

Priority: M (Must) · Milestone: M4 · Ref: 14 §9 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-NET-005 Client–station clock sync (ping/pong)
The system SHALL satisfy this requirement: Client–station clock sync (ping/pong). End-to-end latency reporting (`client.perf`).

Priority: M (Must) · Milestone: M5 · Ref: 17 §3.8 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Station perf channel
- **WHEN** a client subscribes to perf
- **THEN** the station sends one message per second with cap_fps, proc_fps, drops, latency p50 and p95, CPU and tracking quality

### Requirement: FR-NET-008 REST API per 17 §4
The system SHALL satisfy this requirement: REST API per `17` §4.

Priority: M (Must) · Milestone: M4–M8 · Ref: 17 §4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-NET-001 Local-only binding by default
The system SHALL satisfy this requirement: Local-only binding by default. LAN access toggle.

Priority: M (Must) · Milestone: M7 · Ref: 17 §1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Default is local only
- **WHEN** the station starts with `network.lan_enabled` false
- **THEN** it listens on `127.0.0.1` only, and a connection to a LAN address of the host fails

#### Scenario: LAN access on
- **WHEN** the station starts with `network.lan_enabled` true
- **THEN** it listens on `0.0.0.0`, accepts the LAN addresses and the mDNS name of the host in the `Host` check, and gives a remote client without a token access only to the UI files and the pairing endpoints

#### Scenario: Toggle needs a restart
- **WHEN** the owner changes `network.lan_enabled` on the Network page
- **THEN** the station stores the value and the page states that the change applies after a restart

### Requirement: FR-NET-003 Pairing with PIN or QR code
The system SHALL satisfy this requirement: Pairing with PIN or QR code. The owner chooses the role (coach/viewer). PIN attempt limit and rate limiting. Owner is never granted remotely.

Priority: M (Must) · Milestone: M7 · Ref: 17 §2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Owner starts pairing
- **WHEN** the owner presses "Add device" and chooses `coach`
- **THEN** the station shows a 6-digit PIN and a QR code with the LAN URL and a one-time token, both valid for `network.pairing_ttl_s` and bound to `coach`

#### Scenario: QR code uses the selected host
- **WHEN** `network.qr_host` is `192.168.100.9`, the station has that address, and the owner starts a pairing
- **THEN** `qr_payload` starts with `http://192.168.100.9:<port>/pair#t=`

#### Scenario: QR code default skips a virtual interface
- **WHEN** `network.qr_host` is `null`, `docker0` has `172.17.0.1`, and the Wi-Fi interface with the default route has `192.168.100.9`
- **THEN** `qr_payload` uses `192.168.100.9`, not `172.17.0.1`

#### Scenario: Selected host is not available
- **WHEN** `network.qr_host` is `10.0.0.5` and the station has no such address now
- **THEN** `qr_payload` uses the first address of the rank order, and the pairing does not fail

#### Scenario: Remote client pairs with the PIN
- **WHEN** a remote browser sends the correct PIN with its `client_id` and `client_name`
- **THEN** the station returns a random 128-bit client token bound to `coach`, stores only its hash, and the welcome of that client has `role` `coach`

#### Scenario: Remote client cannot choose its role
- **WHEN** a pairing request names a role
- **THEN** the station refuses the request with 400 `invalid_args`

#### Scenario: Attempt limit and rate limit
- **WHEN** a client sends 5 wrong PINs, or more than one PIN attempt per second from one IP address
- **THEN** the 5th failure ends the pairing, and an attempt within 1 s of the last attempt from that address gets 429 without a PIN check

#### Scenario: Viewer cannot run commands
- **WHEN** a `viewer` client sends `cmd` `session.pause`, or `POST /api/v1/session/action`
- **THEN** the station answers `ack` with `ok` false and `error.code` `not_allowed`, or 403 `not_allowed`, and the session does not change

#### Scenario: Coach limits
- **WHEN** a `coach` client sends `session.discard` or changes a Network or Data setting
- **THEN** the station refuses it with `not_allowed`, and the coach can still run session control, nudges, notes and undo

#### Scenario: Owner is never granted remotely
- **WHEN** a client from a non-loopback address connects, with or without a token
- **THEN** the station never gives it the role `owner`

#### Scenario: Paired client receives cues
- **WHEN** a paired `viewer` client is connected during a timed phase
- **THEN** it receives `signal.cue` on the `timer` channel, and its default signal choice is `visual`

### Requirement: FR-NET-004 mDNS advertisement
The system SHALL satisfy this requirement: mDNS advertisement. LAN URL and QR code display.

Priority: S (Should) · Milestone: M7 · Ref: 17 §1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Advertisement while LAN access is on
- **WHEN** `network.lan_enabled` and `network.mdns` are true
- **THEN** the station advertises `_oosst._tcp` with the station name, the port, the station id and the lane in the TXT record

#### Scenario: No advertisement while local only
- **WHEN** `network.lan_enabled` is false or `network.mdns` is false
- **THEN** the station sends no mDNS packets

#### Scenario: LAN URL and QR code
- **WHEN** the owner opens the Network page with LAN access on
- **THEN** the page shows each LAN URL of the station, the mDNS URL, and a QR code of the first LAN URL

#### Scenario: Persistent station id
- **WHEN** the station starts again with the same library
- **THEN** `welcome.data.station.id`, the TXT key `id` and `station_id` of `GET /api/v1/network` have the same UUID as before

#### Scenario: mDNS failure is not fatal
- **WHEN** the mDNS responder cannot start, or the host name is not valid for mDNS
- **THEN** the station runs, logs a warning, and `GET /api/v1/network` gives `mdns_state.state` `failed` and the IP URLs

### Requirement: FR-NET-006 List and revoke paired clients
The system SHALL satisfy this requirement: List and revoke paired clients.

Priority: M (Must) · Milestone: M7 · Ref: 17 §4.8 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: List
- **WHEN** the owner calls `GET /api/v1/pairing/clients`
- **THEN** the station returns each paired client with `client_id`, `client_name`, role, creation time, last-seen time and connection state

#### Scenario: Revoke
- **WHEN** the owner calls `DELETE /api/v1/pairing/clients/{client_id}`
- **THEN** the station deletes the token hash, closes the open sockets of that client, and refuses its next request with 401

#### Scenario: Revoke refuses a persistent cookie
- **WHEN** a paired browser keeps the cookie `oosst_token` (`Max-Age` 1 year) and the owner revokes the client
- **THEN** the station refuses the next request with that cookie with 401

#### Scenario: New pairing of the same client
- **WHEN** a client pairs again with the same `client_id` while a socket of its old token is open or not yet registered
- **THEN** the station closes that socket with `error` `revoked`, and only the new token works

#### Scenario: Only the owner manages pairing
- **WHEN** a `coach` client calls a pairing list, start or revoke endpoint
- **THEN** the station refuses it with 403 `not_allowed`
