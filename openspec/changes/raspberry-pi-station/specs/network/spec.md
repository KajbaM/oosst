## MODIFIED Requirements

### Requirement: FR-NET-003 Pairing with PIN or QR code
The owner SHALL pair a remote client with a 6-digit PIN or a QR code, and SHALL choose its role, `coach` or `viewer`. The station SHALL limit the PIN attempts and their rate, SHALL enforce the permission table of docs/17 §2, and SHALL never give the role `owner` to a remote client, with one exception: a station started with `--headless` SHALL give the role `owner` to the first LAN client that claims it within `network.owner_claim_minutes` after the start, while no client token with the role `owner` exists.

Priority: M (Must) · Milestone: M7 · Ref: 17 §2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Owner starts pairing
- **WHEN** the owner presses "Add device" and chooses `coach`
- **THEN** the station shows a 6-digit PIN and a QR code with the LAN URL and a one-time token, both valid for `network.pairing_ttl_s` and bound to `coach`

#### Scenario: QR code uses the selected host
- **WHEN** `network.qr_host` is `192.168.100.9`, the station has that address, and the owner starts a pairing
- **THEN** `qr_payload` starts with `http://192.168.100.9:<port>/pair#t=`

#### Scenario: QR code default skips a virtual interface
- **WHEN** `network.qr_host` is `null`, `docker0` has `172.17.0.1`, and the Wi-Fi interface with the default route has `192.168.100.9`
- **THEN** `qr_payload` uses `192.168.100.9`, not `172.17.0.1`

#### Scenario: QR code default skips a Windows virtual adapter
- **WHEN** `network.qr_host` is `null` on Windows, `VirtualBox Host-Only Network` has `192.168.56.1`, `vEthernet (WSL)` has `172.29.16.1`, and `Wi-Fi` has `192.168.100.9`
- **THEN** `qr_payload` uses `192.168.100.9`, and the two virtual adapters come after it in `addresses`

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

#### Scenario: Role not known yet
- **WHEN** a page on another computer has no `welcome` from the station yet, for example while the stream connects (`web/src/access.test.ts`)
- **THEN** the page shows no control that needs a role, and shows the controls of its role after the `welcome`; a page on the station computer shows the controls of the owner at once

#### Scenario: Coach limits
- **WHEN** a `coach` client sends `session.discard` or changes a Network or Data setting
- **THEN** the station refuses it with `not_allowed`, and the coach can still run session control, nudges, notes and undo

#### Scenario: Settings of a coach
- **WHEN** a `coach` client changes `storage.backups_keep`, or opens Settings → **Station** (`crates/oosst-station/src/access.rs`, `web/e2e/lanPairing.spec.ts`)
- **THEN** the station answers 403 `not_allowed` for each change of the groups `network`, `station` and `storage`, and the page does not show the fields of these groups

#### Scenario: Owner is never granted remotely
- **WHEN** a station runs without `--headless`, and a client from a non-loopback address connects, with or without a token
- **THEN** the station never gives it the role `owner`, and a stored owner token gives no role

#### Scenario: Owner claim within the window
- **WHEN** a station runs with `--headless`, no owner token exists, `network.owner_claim_minutes` is 30, and a LAN browser sends `POST /api/v1/pairing/claim` with its `client_id` and `client_name` 10 min after the start
- **THEN** the station answers 201 with a random 128-bit client token bound to `owner`, stores only its hash, and `GET /api/v1/pairing/clients` lists the client with `role` `owner`

#### Scenario: Second claim is refused
- **WHEN** a LAN client claimed the role `owner`, and a second LAN client sends `POST /api/v1/pairing/claim`
- **THEN** the station answers 409 `claim_closed`, gives no token, and counts the refused claim in the diagnostics

#### Scenario: No claim without headless
- **WHEN** a station runs without `--headless`, and a LAN client sends `POST /api/v1/pairing/claim`
- **THEN** the station answers 409 `claim_closed`, and `GET /api/v1/pairing/claim` gives `open` false

#### Scenario: No claim after the window
- **WHEN** a station runs with `--headless`, no owner token exists, and a LAN client sends `POST /api/v1/pairing/claim` 30 min or more after the start with `network.owner_claim_minutes` 30
- **THEN** the station answers 409 `claim_closed`

#### Scenario: Reset of the owner opens the claim again
- **WHEN** the user stops the station, runs `oosst-station reset-owner`, and starts the station with `--headless` again
- **THEN** the command deletes each owner token and prints how many, and a LAN client can claim the role `owner` again within the window

#### Scenario: Paired client receives cues
- **WHEN** a paired `viewer` client is connected during a timed phase
- **THEN** it receives `signal.cue` on the `timer` channel, and its default signal choice is `visual`
