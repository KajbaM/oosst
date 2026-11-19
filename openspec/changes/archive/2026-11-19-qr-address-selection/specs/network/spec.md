## MODIFIED Requirements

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
