## MODIFIED Requirements

### Requirement: FR-NET-001 Local-only binding by default
By default (`network.lan_enabled` false), the station SHALL listen on `127.0.0.1` only. With LAN access on, the station SHALL listen on all interfaces and SHALL give a remote client without a token only the UI files and the pairing endpoints. A change of `network.lan_enabled` SHALL apply after a restart. On Windows, with LAN access on, the Network page SHALL tell the owner that Windows Defender Firewall must allow the station program on private networks, and SHALL show the program path and the commands for an administrator. The station SHALL NOT change a firewall rule itself.

Priority: M (Must) · Milestone: M7 · Ref: 17 §1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Default is local only
- **WHEN** the station starts with `network.lan_enabled` false
- **THEN** it listens on `127.0.0.1` only, and a connection to a LAN address of the host fails

#### Scenario: LAN access on
- **WHEN** the station starts with `network.lan_enabled` true
- **THEN** it listens on `0.0.0.0`, accepts the LAN addresses and the mDNS name of the host in the `Host` check, and gives a remote client without a token access only to the UI files and the pairing endpoints

#### Scenario: Toggle needs a restart
- **WHEN** the owner changes `network.lan_enabled` on the Network page
- **THEN** the station stores the value and the page states that the change applies after a restart

#### Scenario: Windows firewall note
- **WHEN** the owner opens the Network page of a station on Windows with `network.lan_enabled` true
- **THEN** `GET /api/v1/network` has `firewall` with `system` `windows`, the path of the running `oosst-station.exe` and the two `netsh advfirewall` commands (delete the rules of the program, add an inbound allow rule for it on private networks), and the page shows them with a link to the Windows install page of the user guide

#### Scenario: No firewall note on other systems
- **WHEN** the station runs on Linux, or `network.lan_enabled` is false
- **THEN** `firewall` is `null` on Linux, and the page shows no firewall note

### Requirement: FR-NET-003 Pairing with PIN or QR code
The owner SHALL pair a remote client with a 6-digit PIN or a QR code, and SHALL choose its role, `coach` or `viewer`. The station SHALL limit the PIN attempts and their rate, SHALL enforce the permission table of docs/17 §2, and SHALL never give the role `owner` to a remote client.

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

#### Scenario: Coach limits
- **WHEN** a `coach` client sends `session.discard` or changes a Network or Data setting
- **THEN** the station refuses it with `not_allowed`, and the coach can still run session control, nudges, notes and undo

#### Scenario: Owner is never granted remotely
- **WHEN** a client from a non-loopback address connects, with or without a token
- **THEN** the station never gives it the role `owner`

#### Scenario: Paired client receives cues
- **WHEN** a paired `viewer` client is connected during a timed phase
- **THEN** it receives `signal.cue` on the `timer` channel, and its default signal choice is `visual`
