## ADDED Requirements

### Requirement: FR-HUB-001 Hub mode
`oosst-station --hub` SHALL start the station without camera and audio capture, SHALL own no shooting session, and SHALL serve the hub UI. The hub SHALL keep its settings, pairings and collected sessions in its own data directory.

Priority: S (Should) · Milestone: - · Ref: 14 §7 · Origin: project owner request, 2026-12-15

#### Scenario: No capture in hub mode
- **WHEN** the station starts with `--hub`
- **THEN** it opens no camera and no audio device, and `GET /api/v1/info` gives `mode` `hub`

#### Scenario: No shooting session on the hub
- **WHEN** a client sends `session.start` to the hub
- **THEN** the hub answers with the error `not_supported_in_hub_mode`

### Requirement: FR-HUB-002 Station discovery
The hub SHALL list the stations that advertise `_oosst._tcp` with mDNS, with the station id, the name, the lane number, the address and the state (online, offline with the last time seen). The user SHALL also add a station by its address. The hub SHALL identify a station by its station id, not by its address, and SHALL check the id at the address before it sends a PIN, a token or a command.

Priority: S (Should) · Milestone: - · Ref: 17 §1 · Origin: project owner request, 2026-12-15

#### Scenario: Two stations on the network
- **WHEN** two stations advertise `_oosst._tcp` on the network of the hub
- **THEN** the hub lists both, sorted by lane number, each with its id, name, lane and address

#### Scenario: Station with a new address
- **WHEN** a known station advertises again with another IP address
- **THEN** the hub shows one entry for the station id, with the new address

#### Scenario: Two stations changed their addresses
- **WHEN** two paired lanes have exchanged their addresses and the user sends a range command to both (`crates/oosst-station/src/hub_range_tests.rs`)
- **THEN** no lane gets a command, each lane gives `station_changed`, the hub shows both as offline and counts them in `discovery.identity_mismatches`, and both stay paired

#### Scenario: Station starts after the hub
- **WHEN** the stored address of a manual station is old and its lane number changed (`crates/oosst-station/src/hub_stations_tests.rs`)
- **THEN** the next check finds the station at the added URL and shows it online with the new lane number

#### Scenario: Two stations with one station id
- **WHEN** the user adds a second running station with the station id of a listed station
- **THEN** the hub answers 409 `duplicate_station_id` with the address of the listed station, and the list does not change

#### Scenario: Two advertised stations with one station id
- **WHEN** mDNS finds a second station with the station id of an online station, at another address (`fr_hub_002_a_second_station_with_the_same_id_is_reported`)
- **THEN** the list keeps the first station, and the hub view names the second station with its address
- **AND WHEN** the first station goes offline
- **THEN** the list shows the second station

#### Scenario: Station added by address
- **WHEN** mDNS is blocked and the user adds `http://192.168.1.21:8080/`
- **THEN** the hub reads the station id from the station and lists the station

#### Scenario: Station removed from the list
- **WHEN** the owner removes a station of the list (`crates/oosst-station/src/hub_stations_tests.rs`)
- **THEN** the hub deletes its entry, its stored address and its token, a restart of the hub does not bring it back, and the collected sessions stay

### Requirement: FR-HUB-003 Hub pairing with each station
The hub SHALL pair with each station as a `coach` client with the PIN of FR-NET-003, SHALL store one token for each station id in its data directory, and SHALL show a station whose token was revoked as "Not paired".

Priority: S (Should) · Milestone: - · Ref: 17 §2 · Origin: project owner request, 2026-12-15

#### Scenario: Pair a lane
- **WHEN** the user selects a station on the hub and types the PIN that the station shows
- **THEN** the hub stores the token for that station id, and connects to the station after a restart of the hub without a new PIN

#### Scenario: Token revoked on the station
- **WHEN** the owner of the station revokes the hub client (FR-NET-006)
- **THEN** the hub shows the lane as "Not paired" and sends no more commands to it

#### Scenario: Revoke while a browser shows the lane
- **WHEN** a station sends `error` `revoked` on the relay connection of the hub (`crates/oosst-station/src/hub_relay_tests.rs`)
- **THEN** the hub deletes the token of that station, the list shows `paired` false, and the browser gets the close code 1013 and no `error`, so it keeps its own pairing with the hub

#### Scenario: Pairing, restart and revoke over real sockets
- **WHEN** a hub lists a station on loopback, the owner of the station starts a coach pairing, and the hub sends a wrong PIN, then the right PIN, then starts again on the same folder, and then the owner revokes the hub (`crates/oosst-station/src/pairing_tests.rs`, `crates/oosst-station/src/hub_pairing.rs`)
- **THEN** the wrong PIN gives 409 `pairing_refused` with `remaining` 4, the right PIN gives `{station_id, paired: true, role: "coach"}` and a `paired_client` row `OOSST hub` on the station, the token file has mode 600 on Unix, the new hub lists the station as paired and its token check is valid, and after the revoke the token check deletes the token and the list shows `paired` false

#### Scenario: Token check for each peer
- **WHEN** a client calls `GET /api/v1/pairing/me` without a token, with a wrong token, with the cookie only, and with a valid viewer token from loopback and from the LAN, and after the revoke of that token (`crates/oosst-station/src/pairing_tests.rs`)
- **THEN** each call without a valid Bearer token gets 401 `unauthorized` with `Cache-Control: no-store`, and the valid token gets its `client_id` and the role `viewer` without the token

### Requirement: FR-HUB-004 Live grid of all lanes
The hub UI SHALL show a grid with one tile for each paired station: the live target with the trace, the last score, the session phase, the connection state and the round-trip time. The hub SHALL relay the station channels to each browser client with the sequence numbers and the `gap` messages of the station.

Priority: S (Should) · Milestone: - · Ref: 13, 17 §3 · Origin: project owner request, 2026-12-15

#### Scenario: Identical streams for two hub clients
- **WHEN** two browser clients open `GET /api/v1/hub/stations/{station_id}/ws` of the hub while a lane is in a session (`crates/oosst-station/src/hub_relay_tests.rs`)
- **THEN** both get the same aim samples and shots of that lane, with the same sequence numbers and without a `gap`

#### Scenario: Reconnect through the hub
- **WHEN** a browser client of the hub closes its socket for 1.5 s and connects again with `hello.data.resume`
- **THEN** it gets the same epoch and the missing aim samples, without a missing sequence number and without a `gap`

#### Scenario: Lane connection lost
- **WHEN** the connection between the hub and a station stops
- **THEN** the hub closes the browser socket with code 1013 and the reason `station connection lost` and counts it in `relay.lost`, the tile shows "Connection lost" and the time of the last data, and after the reconnect the browser gets the missing data or an explicit `gap`

#### Scenario: Lane computer is off
- **WHEN** a browser client opens the relay of a listed and paired station that does not answer
- **THEN** the hub refuses the upgrade with 502 `station_unreachable` and counts it in `relay.lost`, so the tile never shows "Connected"

#### Scenario: Custom target of a lane
- **WHEN** a lane uses a custom target that only its own library has
- **THEN** the tile shows that target, from `GET /api/v1/hub/stations/{station_id}/targets/{target_id}`

#### Scenario: Changed target and target swap
- **WHEN** a custom target of a lane changes between two sessions, and the second session uses it (`web/src/hub/HubView.tsx`)
- **THEN** the tile reads the target again and draws the new face
- **AND WHEN** the lane changes to another target face in a session (`web/src/hub/hubModel.test.ts`)
- **THEN** the tile shows the score of the last shot of the former face, but does not draw this shot on the new face

#### Scenario: Sighters on a lane
- **WHEN** a lane starts an ISSF match, so its next shot is a sighter, and later changes to the match shots
- **THEN** the target of the tile shows the triangle of FR-LIVE-010 in its top right corner, and then it does not

#### Scenario: Lost samples and lost tracking
- **WHEN** a lane sends a `gap`, and later `tracking_lost`
- **THEN** the trace has no line across the lost samples, the tile shows the number of lost data parts, and the trace is empty after `tracking_lost`

#### Scenario: Wrong clock of a lane
- **WHEN** the clock of a lane is 3 days behind the clock of the hub, and the clock of the hub is 2 hours ahead of the browser (`web/e2e/hub.spec.ts`, `crates/oosst-station/src/hub_identity.rs`)
- **THEN** the tile of the lane shows "3 days behind the hub", and the hub view shows a warning for the clock of the hub; a difference below 5 minutes shows no warning

#### Scenario: Lane writes the code with an escape
- **WHEN** a lane sends `error` with the code `\u0072evoked` through the relay (`crates/oosst-station/src/hub_relay.rs`)
- **THEN** the hub reads it as `revoked` for its own station token, and the browser client stays paired with the hub

#### Scenario: The relay forwards no commands
- **WHEN** a browser client of the hub sends `cmd` through the relay, or opens the relay of a station that the hub does not list or has no token for
- **THEN** the hub answers the command with `ack` `not_allowed` and counts it in `relay.refused_messages`, and it refuses the upgrade with 404 `not_found` or 409 `not_paired`

### Requirement: FR-HUB-005 Range commands to selected lanes
The hub SHALL send a session command (start the preparation, the sighting or the match, pause, stop) to each selected lane, SHALL start the lanes within 100 ms of the same time, and SHALL show for each lane if the station applied or refused the command.

Priority: S (Should) · Milestone: - · Ref: 12, 17 §3.7 · Origin: project owner request, 2026-12-15

#### Scenario: Synchronised match start
- **WHEN** the user selects 4 lanes and starts a 10 m air pistol match
- **THEN** each of the 4 stations starts the preparation, and the start times of the 4 sessions are within 100 ms of each other

#### Scenario: A lane refuses
- **WHEN** one of the selected stations has no calibration and refuses the start
- **THEN** the hub shows that lane with the reason of the station, and the other lanes start

#### Scenario: End asks first
- **WHEN** 4 lanes are selected and the user clicks "End" (`web/src/hub/RangeBar.test.tsx`)
- **THEN** the hub sends no command and asks; it sends the command after "End the selected lanes (4)", and no command after "Cancel"

### Requirement: FR-HUB-006 Results board
The hub SHALL show a results board with one row for each lane: the shooter, the discipline, the number of shots, the total score and the series scores, from the shot lists of the stations.

Priority: S (Should) · Milestone: - · Ref: 07, 12 · Origin: project owner request, 2026-12-15

#### Scenario: Score update
- **WHEN** a lane records a shot
- **THEN** the results board shows the new total of that lane within 1 s

#### Scenario: Decimal and integer scores
- **WHEN** a lane has a series with 96 points (99.8 decimal), and the user selects "Integer" in the toolbar of the hub (FR-SCO-010)
- **THEN** the total of the row changes from "99.8 / 96" to "96 / 99.8", and the series changes from "99.8" to "96"

#### Scenario: Lane without a connection
- **WHEN** the connection to a lane stops after 12 shots
- **THEN** the row keeps the 12 shots and the total, and it shows the time of the last data

### Requirement: FR-HUB-007 Collection of finished sessions
The hub SHALL copy the `.oosst` export of each finished session of a paired station into its own library with the import of FR-DATA-005, and SHALL copy it again after a change on the station. The hub SHALL NOT replace a copy that the user changed on the hub, and SHALL NOT bring back a copy that the user deleted there. The station SHALL keep its own copy.

Priority: C (Could) · Milestone: - · Ref: 16 §7 · Origin: project owner request, 2026-12-15

#### Scenario: Session collected
- **WHEN** a lane finishes a session while the hub is connected
- **THEN** the session opens in the History of the hub with the same shots, scores and traces as on the station

#### Scenario: Correction on the station after the collection
- **WHEN** the user corrects a collected session on the station (`crates/oosst-station/tests/hub_collect.rs`)
- **THEN** the copy in the library of the hub gets the corrected values

#### Scenario: Session changed on the hub and on the station
- **WHEN** a collected session changes on the hub and later on the station
- **THEN** the hub keeps its copy, and the tile of the lane shows the number of conflicts

#### Scenario: Copy deleted on the hub
- **WHEN** the user deletes a collected session in the History of the hub
- **THEN** the session does not come back, and the station keeps it

#### Scenario: Session that the hub cannot copy
- **WHEN** 4 sessions of a station always fail and a fifth session is good
- **THEN** the hub collects the fifth session, and the tile of the lane shows the number of failed sessions with the last error

#### Scenario: Other session in the file
- **WHEN** a lane answers the export of one session with the file of another session (`crates/oosst-station/src/history/archive_tests.rs`)
- **THEN** the hub refuses the file, no session of the hub changes, and the tile of the lane shows the error

#### Scenario: Failed session deleted on the station
- **WHEN** the hub cannot copy a session, and the user then deletes this session on the station (`crates/oosst-station/src/hub_collect.rs`)
- **THEN** the session leaves the number of failed sessions of the lane after 1 hour without a new try

#### Scenario: Lane that answers slowly
- **WHEN** one lane needs a long time for its answer (`crates/oosst-station/src/hub_collect.rs`)
- **THEN** the hub collects the sessions of the other lanes in the same time, and it holds at most 2 session files in memory
