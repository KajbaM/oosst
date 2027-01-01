# Network Specification

## Purpose
Network access to the station: the WebSocket protocol, the REST API, LAN access, pairing, mDNS, the list of paired clients and the request origin checks. Narrative: `docs/design/17-api-and-protocol.md`.

## Requirements

### Requirement: FR-NET-002 Sequence-numbered WebSocket channels with replay
The station SHALL number the messages of each WebSocket channel with its own sequence, SHALL send each client the same sequence, SHALL replay missed messages from a buffer on resume, and SHALL report each lost range with an explicit `gap` message.

Priority: M (Must) · Milestone: M4 · Ref: 17 §3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** two clients receive the `aim` channel at different read rates
- **THEN** both clients receive the same aim messages with the same `seq` values 1, 2, 3 and so on, with no `gap` message, and a read of one client does not remove messages for the other

#### Scenario: Resume replays missed messages
- **WHEN** a client reconnects with the epoch and the next `seq` of each channel, and the missed messages are still in the replay buffer
- **THEN** the station sends the missed messages of all channels in the order of the hub, then the new messages, without a gap

#### Scenario: Expired replay gives a gap
- **WHEN** a client resumes from a `seq` that is older than the replay buffer
- **THEN** the station sends `gap` with `from_seq`, `to_seq`, `reason` `expired` and the epoch, then the messages that the buffer still holds

#### Scenario: Other epoch gives a gap
- **WHEN** a client resumes with an epoch of an earlier station run
- **THEN** the station sends `gap` with `reason` `epoch` and does not replay messages

#### Scenario: Slow client
- **WHEN** the send queue of one client is full
- **THEN** the station drops the oldest messages of that client only, sends `gap` with `reason` `slow_client` and the `dropped` count, and counts the drops in the diagnostics

#### Scenario: Reconnect without a missing segment
- **WHEN** a browser client is offline for 5 s and connects again (E2E-03)
- **THEN** the aim sequences that it receives are contiguous, and the client has no gap

#### Scenario: Protocol mismatch
- **WHEN** a client sends `hello` with a protocol other than `oosst.v1`
- **THEN** the station sends `error` with `code` `protocol_mismatch` and closes the socket

#### Scenario: Commands over WebSocket
- **WHEN** a client sends cmd session.pause with an id
- **THEN** the station runs the command through the session actor and answers ack with the same id and ok true

#### Scenario: Unknown command
- **WHEN** a client sends cmd with an unknown name
- **THEN** the station answers ack with ok false and error.code unknown_command, and the socket stays open

#### Scenario: Silent connection
- **WHEN** an open connection gives no message for more than 12 s, for example after a loss of Wi-Fi, or a new socket does not open in 12 s (`web/src/stream.test.ts`)
- **THEN** the client shows `reconnecting`, connects again and resumes from the next `seq` of each channel, and a connection with one message each second stays open

### Requirement: FR-NET-009 Origin check on WebSocket upgrades and state-changing requests
The station SHALL refuse with 403 each request whose `Host` header does not name the station, and each WebSocket upgrade or state-changing request whose `Origin` is not the station origin or a configured origin.

Priority: M (Must) · Milestone: M4 · Ref: 14 §9 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a request has `Host` `attacker.example`, or a `POST` or a WebSocket upgrade has `Origin` `http://evil.example`
- **THEN** the station answers 403, counts the request in `rejected_host` or `rejected_origin` of the security diagnostics, and accepts the same requests with a loopback `Host` and the station origin

#### Scenario: Allowed hosts
- **WHEN** a request has `Host` `127.0.0.1`, `localhost` or `[::1]` with the bound port
- **THEN** the station accepts the host, and refuses a loopback host with another port or without a port

#### Scenario: Reads and non-browser clients
- **WHEN** a `GET` request that is not an upgrade has a foreign `Origin`, or a state-changing request has no `Origin`
- **THEN** the station accepts the request

#### Scenario: Configured origins
- **WHEN** `OOSST_ALLOWED_ORIGINS` names an `http` or `https` origin
- **THEN** the station accepts that origin and its host, and ignores an origin with another scheme

### Requirement: FR-NET-005 Client–station clock sync (ping/pong)
The station SHALL answer each `ping` with a `pong` that has the client time and the station receive and send times, and SHALL store the latency report `client.perf` of each client in the diagnostics.

Priority: M (Must) · Milestone: M5 · Ref: 17 §3.8 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a client sends `ping` with an id and `t0`
- **THEN** the station answers `pong` with the same id and `t0`, the station times `t1` and `t2` with `t1` not later than `t2`, and `session_offset_us`

#### Scenario: Client clock offset and latency report
- **WHEN** the client receives pongs and aim messages
- **THEN** the client estimates the clock offset from the pong with the smallest round-trip time, and sends `client.perf` each second with `aim_received`, and with `e2e_p50_ms`, `e2e_p95_ms` and `rtt_ms` when it has these values

#### Scenario: Station stores the client report
- **WHEN** a client sends `client.perf`
- **THEN** the station shows the known fields of the report for that client in `GET /api/v1/diagnostics`, ignores unknown fields, and answers a field with a wrong type with `invalid_args`

#### Scenario: Station perf channel
- **WHEN** a client subscribes to perf
- **THEN** the station sends one message per second with cap_fps, proc_fps, drops, latency p50 and p95, CPU and tracking quality

#### Scenario: Page without a live trace
- **WHEN** no aim sample arrives for one second (`web/src/streamWake.test.ts`)
- **THEN** the client asks the browser for no frame callback, and `client.perf` has no `render_fps` until the next aim sample

### Requirement: FR-NET-008 REST API per 17 §4
The station SHALL serve the REST API of `17` §4 under `/api/v1`. A client that is not on the loopback address SHALL need a client token, except for the public routes (UI files, `GET /api/v1/info`, pairing). Each error SHALL use the matching HTTP status and the body `{"error":{"code","message","details"}}`.

Priority: M (Must) · Milestone: M4–M8 · Ref: 17 §4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a client sends invalid shooter bodies to `POST /api/v1/shooters`, and asks for an unknown shooter id (`crates/oosst-station/tests/shooters_api.rs`)
- **THEN** each invalid body gets 400 with `error.code` `invalid_args`, a string `error.message` and the refused field in `error.details.field`, and the unknown id gets 404 with `error.code` `not_found`

#### Scenario: A remote client without a token
- **WHEN** a client at `192.168.1.20` without a token calls the station (`crates/oosst-station/src/ws_lan_tests.rs`)
- **THEN** `GET /api/v1/info` gives 200, `/` and `/live` give no 401 or 403, `GET /api/v1/session`, `GET` and `PATCH /api/v1/settings/app`, `GET /api/v1/history/sessions`, `POST /api/v1/session/action` and the WebSocket upgrade give 401 with `error.code` `unauthorized`, and the session keeps running

#### Scenario: Route roles follow the API document
- **WHEN** the test reads the route table and the pairing routes of `17` §4.8 (`crates/oosst-station/src/access.rs`)
- **THEN** each pairing route has the class of the document (`owner` or `public`), the table has no duplicate route, an unknown route has no class, and an unknown command is allowed for the owner only

#### Scenario: The route table matches the station
- **WHEN** the test reads `17` §4.10, the permission table and the router (`crates/oosst-station/src/api_route_tests.rs`)
- **THEN** the three have the same methods and paths, the classes of the document and of the permission table are the same, no planned route exists, and each full route that `17` names is in the route table or in the list of planned routes

#### Scenario: A range of live samples
- **WHEN** a client asks for `GET /api/v1/live/aim` with the epoch and the sequence numbers that it received over the WebSocket (`crates/oosst-station/tests/data_ranges.rs`, `crates/oosst-station/src/hub_tests.rs`)
- **THEN** the answer has the same samples in batches of one episode with consecutive numbers, and another epoch or a start before the buffer gets 410 with `error.code` `gone`

#### Scenario: A range of stored samples
- **WHEN** a client asks for `GET /api/v1/sessions/{id}/aim` with a time range (`crates/oosst-station/src/history/tests_ranges.rs`)
- **THEN** the answer has each stored record of the range in time order, a trace break is a record without a position, and an unknown session gets 404 with `error.code` `not_found`

#### Scenario: Statistics of a part of a session
- **WHEN** a client asks for `GET /api/v1/sessions/{id}/stats` with the scope `session`, `series:<n>` or `phase:<id>` and a list of shot kinds (`crates/oosst-station/src/history/tests_ranges.rs`)
- **THEN** the statistics of the core cover only the shots of this part and of these kinds, without excluded shots and calibration shots, and an unknown series or phase gets 404 with `error.code` `not_found`

#### Scenario: Each error has the JSON error body
- **WHEN** a client reads or deletes an item that does not exist on each route with an id, sends a wrong method, asks for an unknown path under `/api/`, or sends a session command that the session refuses (`crates/oosst-station/src/api_route_tests.rs`)
- **THEN** each error answer has `error.code` and a text in `error.message`: 404 `not_found`, 405 `method_not_allowed` and 409 `invalid_state`

#### Scenario: Text filter of the session list
- **WHEN** the library has the sessions "100% dry" and "100 dry", and a client asks for `GET /api/v1/sessions?q=` with the text `0%` (`crates/oosst-station/src/history/tests_reads.rs`)
- **THEN** the answer has only the session "100% dry", because `%`, `_` and `\` in the filter stand for themselves

### Requirement: FR-NET-001 Local-only binding by default
By default (`network.lan_enabled` false), the station SHALL listen on `127.0.0.1` only. With LAN access on, it SHALL listen on all interfaces and SHALL give a remote client without a token only the UI files and the pairing endpoints. A change SHALL apply after a restart. On Windows, the Network page SHALL then show the firewall commands. The station SHALL NOT run them.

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
The owner SHALL pair a remote client with a 6-digit PIN or a QR code, and SHALL choose its role, `coach` or `viewer`. The station SHALL limit the PIN attempts and their rate, SHALL enforce the permission table of docs/17 §2, and SHALL never give the role `owner` to a remote client, except for the one owner claim of a `--headless` station (docs/17 §2).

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

#### Scenario: Owner is never granted remotely
- **WHEN** a client from a non-loopback address connects to a station without `--headless`, with or without a token
- **THEN** the station never gives it the role `owner`

#### Scenario: Paired client receives cues
- **WHEN** a paired `viewer` client is connected during a timed phase
- **THEN** it receives `signal.cue` on the `timer` channel, and its default signal choice is `visual`

#### Scenario: Settings of a coach
- **WHEN** a `coach` client changes `storage.backups_keep`, or opens Settings → **Station** (`crates/oosst-station/src/access.rs`, `web/e2e/lanPairing.spec.ts`)
- **THEN** the station answers 403 `not_allowed` for each change of the groups `network`, `station` and `storage`, and the page does not show the fields of these groups

### Requirement: FR-NET-004 mDNS advertisement
With LAN access and `network.mdns` on, the station SHALL advertise `_oosst._tcp` with mDNS and a persistent station id. The Network page SHALL show the LAN URLs, the mDNS URL and a QR code. An mDNS failure SHALL NOT stop the station.

Priority: S (Should) · Milestone: M7 · Ref: 17 §1 · Origin: `docs/archive/04-functional-requirements.md`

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
Only the owner SHALL list the paired clients, start a pairing and revoke a client. The list SHALL show the role, the last-seen time and the connection state of each client. A revoke SHALL delete the token hash, close the open sockets of the client and refuse its next request with 401.

Priority: M (Must) · Milestone: M7 · Ref: 17 §4.8 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: List
- **WHEN** the owner calls `GET /api/v1/pairing/clients`
- **THEN** the station returns each paired client with `client_id`, `client_name`, role, creation time, last-seen time and connection state

#### Scenario: Revoke
- **WHEN** the owner calls `DELETE /api/v1/pairing/clients/{client_id}`
- **THEN** the station deletes the token hash, closes the open sockets of that client, and refuses its next request with 401

#### Scenario: Revoke refuses a persistent cookie
- **WHEN** a paired browser keeps the cookie `oosst_token` (`Max-Age` 1 year) and the owner revokes the client
- **THEN** the station refuses the next request with that cookie with 401

#### Scenario: Reason after a revoke
- **WHEN** the owner revokes a client, and a request of its browser gets the 401 before the live connection closes
- **THEN** the 401 has `details.reason` = `revoked`, and the pairing page shows that the owner revoked the access

#### Scenario: New pairing of the same client
- **WHEN** a client pairs again with the same `client_id` while a socket of its old token is open or not yet registered
- **THEN** the station closes that socket with `error` `revoked`, and only the new token works

#### Scenario: Only the owner manages pairing
- **WHEN** a `coach` client calls a pairing list, start or revoke endpoint
- **THEN** the station refuses it with 403 `not_allowed`

#### Scenario: Revoke ends the relay and the preview
- **WHEN** the owner of a hub revokes a client that watches a lane through the relay and has an open camera preview
- **THEN** the hub closes the relay socket with `error` `revoked`, and the preview ends

### Requirement: FR-NET-010 Bounded session snapshot with a shot list revision
The `state` message, the `welcome` snapshot and the `snapshot` reply SHALL carry at most the last 20 shots of the live session, with `shots_offset` and `shots_revision`. Each change of the shot list SHALL increment `shots_revision` and SHALL send one `shot.*` message with the new value. The UI SHALL keep the full shot list of the live session.

Priority: M (Must) · Milestone: M9 · Ref: 17 §3.4, §3.6 · Origin: OpenSpec change state-recent-shots

#### Scenario: A long session sends a bounded state
- **WHEN** a live session has 25 shots and a client receives the next `state` message
- **THEN** `shots` has the shots 6 to 25 in their session order, `shots_offset` is 5, and `shots_revision` is the revision of the last `shot.*` message

#### Scenario: A short session sends all shots
- **WHEN** a live session has 12 shots and a client receives the next `state` message
- **THEN** `shots` has the 12 shots and `shots_offset` is 0

#### Scenario: REST keeps the full list
- **WHEN** a client calls `GET /api/v1/session` during a live session with 25 shots
- **THEN** the response has the 25 shots, `shots_offset` 0 and the same `shots_revision` as the next `state` message

#### Scenario: Each shot change has a message with the revision
- **WHEN** the session gets a new shot, a follow-through update, a placement correction (FR-CAL-014) and a shot deletion, in this order, with revision 7 before them
- **THEN** each change sends one `shot.*` message, and their `shots_revision` values are 8, 9, 10 and 11, in this order, without a missing value

#### Scenario: The UI keeps the older shots
- **WHEN** the UI shows a live session with 25 shots and a `state` message with the last 20 shots arrives
- **THEN** the shot table and the target show the 25 shots

#### Scenario: The UI loads the list again after a missed revision
- **WHEN** the UI has revision 8 and it receives a `state` or `shot.*` message with revision 10
- **THEN** the UI loads `GET /api/v1/session` and shows its full shot list

#### Scenario: State during the load of the list
- **WHEN** a `state` message with the status `ended` or with another session arrives while the UI loads the shot list, and the answer has the former status or the former session (`web/src/liveStation.test.ts`)
- **THEN** the UI keeps the status and the session of the `state` message, and takes only the shots of the same session from the answer

#### Scenario: Late answer of a command
- **WHEN** the answer to Pause arrives after the answer to Resume, or the answer to a command for the former session arrives after the start of a new session (`web/src/liveStation.test.ts`)
- **THEN** the UI keeps the newer status and the new session, because it ignores an answer with a lower `now_us` or `shots_revision` and an answer of the former session

#### Scenario: The stored session keeps all shots
- **WHEN** a live session with 25 shots ends and the user opens it in History
- **THEN** History shows the 25 shots

### Requirement: FR-NET-011 Bounded episode and sound event lists in the session snapshot
The `state` message, the `welcome` snapshot and the `snapshot` reply SHALL carry at most the last 20 `episodes` and the last 20 `sound_events` of the live session, with `episodes_offset` and `sound_events_offset`. `GET /api/v1/session` SHALL keep the full lists. The UI SHALL keep the older sound events of the live session in its sound log.

Priority: S (Should) · Milestone: M9 · Ref: 17 §3.4 · Origin: OpenSpec change state-bounded-lists

#### Scenario: A long session sends bounded lists
- **WHEN** a live session has 30 closed episodes and 25 sound events, and a client receives the next `state` message
- **THEN** `episodes` has the episodes 11 to 30 in their time order with `episodes_offset` 10, and `sound_events` has the sound events 6 to 25 with `sound_events_offset` 5

#### Scenario: A short session sends the full lists
- **WHEN** a live session has 12 episodes and 8 sound events, and a client receives the next `state` message
- **THEN** `episodes` has the 12 episodes, `sound_events` has the 8 sound events, and both offsets are 0

#### Scenario: REST keeps the full lists
- **WHEN** a client calls `GET /api/v1/session` during a live session with 30 episodes and 25 sound events
- **THEN** the response has the 30 episodes and the 25 sound events, and both offsets are 0

#### Scenario: The UI keeps its sound log
- **WHEN** the sound log of the UI shows 25 sound events of the live session, and a `state` message with the last 20 sound events arrives
- **THEN** the sound log still shows the 25 sound events

#### Scenario: The lists of a state message do not grow with the session
- **WHEN** an actor-level session reaches 300 shots and then 900 shots with the same shot cycle
- **THEN** the JSON length of `shots`, `episodes` and `sound_events` together in the `state` message at 900 shots is at most 10 % larger than at 300 shots

### Requirement: FR-NET-012 A pairing does not replace the owner
The station SHALL refuse a pairing with the `client_id` of a client that has the role `owner`, with 409 `is_owner`. The owner SHALL keep its role and its token, the owner claim SHALL stay closed, and the pairing SHALL stay open for another device.

Priority: M (Must) · Milestone: - · Ref: 17 §2

#### Scenario: Pairing with the id of the owner
- **WHEN** a device owns a `--headless` station, and a client in the claim window sends the correct PIN with the `client_id` of the owner (`crates/oosst-station/src/pairing_claim_tests.rs`)
- **THEN** the client gets 409 `is_owner`, the token of the owner still opens the owner routes, no claim is possible, and another `client_id` can pair with the same PIN

#### Scenario: Text of the pairing page
- **WHEN** the station refuses the pairing with 409 (`web/src/PairPage.test.ts`)
- **THEN** the page shows "This device is the owner of the station. Pair another device."

### Requirement: FR-NET-013 Wake of the client device
When the page is visible again or the network comes back, the client SHALL connect at once if it has no connection, and SHALL end an open connection that gives no message in 3 s. The client SHALL replace its clock samples when a new sample shows that a clock stopped. A hidden page SHALL NOT count lost render frames.

Priority: S (Should) · Milestone: - · Ref: 17 §3.8 · Origin: `stream-wake`

#### Scenario: Page visible again without a connection
- **WHEN** the client waits for its next attempt to connect, and the page is visible again or the browser is online again (`web/src/streamWake.test.ts`)
- **THEN** the client connects at once, makes no second socket, and starts again with the shortest delay between two attempts

#### Scenario: Socket that died in the sleep
- **WHEN** the page is visible again and the open socket gives no message in 3 s
- **THEN** the client closes the socket and connects again with a resume

#### Scenario: Live socket after the wake
- **WHEN** the page is visible again and the station sends a message in 3 s
- **THEN** the client keeps the socket

#### Scenario: Clock that stopped in the sleep
- **WHEN** the offset of a new clock sample differs from the best sample by more than half of both round trips and 5 ms
- **THEN** the client uses only the new sample, also when its round trip is longer

#### Scenario: Hidden page
- **WHEN** the page is hidden for 60 s and visible again
- **THEN** `client.perf` counts no lost frame for this time

### Requirement: FR-NET-014 The owner can cancel a pairing
The owner SHALL be able to cancel an open pairing. Its PIN and its one-time token SHALL then stop working at once. The Network page SHALL show a PIN only while the station accepts it.

Priority: M (Must) · Milestone: - · Ref: 17 §4.8

#### Scenario: Cancel of a pairing
- **WHEN** the owner starts a pairing and clicks **Cancel pairing**, and a device then sends the PIN (`crates/oosst-station/src/pairing_tests.rs`)
- **THEN** the device gets 404 `not_found`, and the page does not show the PIN

#### Scenario: Only the owner cancels
- **WHEN** a `coach` client or a client without a token sends `DELETE /api/v1/pairing`
- **THEN** the station answers 403 `not_allowed` or 401 `unauthorized`, and the pairing stays open

#### Scenario: Cancel fails
- **WHEN** the request of the cancel fails (`web/src/NetworkSettings.test.ts`)
- **THEN** the page shows the error, and the PIN stays

#### Scenario: Too many wrong PINs
- **WHEN** the 5th wrong PIN ends the pairing while the page shows it (`web/src/NetworkSettings.test.ts`)
- **THEN** the page removes the PIN and tells the reason

### Requirement: FR-NET-015 Pairing with more than one station on a computer
A browser SHALL stay paired with each station and with the range hub when they run on one computer with different ports. A client that paired with an earlier version SHALL stay paired after an update.

Priority: M (Must) · Milestone: - · Ref: 17 §2 · Origin: change `pairing-cookie-port`, 2026-12-29

#### Scenario: Station and hub on one computer
- **WHEN** a tablet pairs with the station and then with the hub of the same computer (`crates/oosst-station/src/pairing_token_tests.rs`)
- **THEN** the station and the hub both accept the requests and the WebSocket of the tablet

#### Scenario: Cookie of another port
- **WHEN** a request has only the token cookie of another port
- **THEN** the station answers 401 `unauthorized`

#### Scenario: Paired for more than one year
- **WHEN** a paired tablet has its token, but the browser deleted the token cookie at the end of its life of one year (`crates/oosst-station/src/pairing_tests.rs`, `web/src/unauthorized.test.ts`)
- **THEN** the station refuses the WebSocket, the page asks `GET /api/v1/pairing/me` with the token, the answer sets the cookie again, and the next WebSocket opens without a new pairing

#### Scenario: Update of the station
- **WHEN** a client sends the cookie `oosst_token` of an earlier version with a valid token
- **THEN** the station accepts the client with its stored role
