## Context
Each station is the single writer of its session (A5) and gives each client its own sequence-numbered streams (A6). The station advertises `_oosst._tcp` with the station id, the name and the lane (FR-NET-004). Remote clients pair with a PIN or a QR code and get the role `coach` or `viewer` (FR-NET-003).

## Goals and non-goals
- Goals: one screen for all lanes; one action to start a match on the selected lanes; one place for the sessions of a range day.
- Non-goals: the hub does not process frames or audio; the hub does not change the session state of a station directly; no cloud or internet service (A14); no electronic-target integration.

## Decisions
1. **The hub is a mode of the same binary.** `oosst-station --hub` uses the same web server, library, settings and pairing code. A second binary would duplicate them.
2. **The hub relays the station streams.** A browser cannot browse mDNS, and a direct connection from the browser to each station needs each station to accept the hub origin (FR-NET-009) and needs a token for each station in the browser. The hub keeps the station tokens and opens one station connection for each browser client, so each browser client has its own sequence numbers and `gap` messages (A6). The bandwidth is small: about 100 aim samples a second for each lane, and the camera preview only on request.
3. **Range commands are station commands.** The hub sends the existing session commands to each station, with the role `coach`. The station validates and applies them as for any coach. The hub shows the answer of each lane and never hides a refusal (A10).
4. **Synchronised start.** The hub estimates the offset of each station clock from the pong with the smallest round-trip time (FR-NET-005), and sends the start with a station time 2 s in the future. The tolerance is 100 ms. If the station does not support a start at a given time, the change adds that field to the session command (docs/17 §3.7).
5. **Collection.** The hub downloads the `.oosst` export of each finished session and imports it with the import path of FR-DATA-005. The station keeps its own copy.
6. **Own data folders of the hub.** *(Task 1.1, 2026-12-20.)* The hub puts its settings files and its library in the subfolder `hub/` of the settings folder and of the OS or portable library folder (`locations.rs`). A `station.data_dir` in the settings of the hub is used without a subfolder. Reason: this is the most conservative default. A hub never opens the library of a station on the same computer, and the user can still select a folder.
7. **Hub mode refusals.** *(Task 1.1, 2026-12-20.)* `--hub` with `--simulate`, `record-raw` or `replay` stops with an error, because each one needs the capture devices. The hub refuses each `cmd` of the docs/17 §3.7 table with `not_supported_in_hub_mode`. It refuses the device routes and the routes that change the live session with 409 and the same code, because 409 is the status of a request that the current state does not let run. The hub starts no input loop, no device watcher and no perf sampler (`StationMode::tasks`).

8. **Connections from the hub to the stations.** *(Accepted by the project owner 2026-12-20, ADR-023.)* The hub connects only to the stations that it found with mDNS or that the user added, and only to a loopback, private or link-local address. The delta spec changes NFR-SEC-002 to say this. A station without `--hub` still opens no outbound connection.

9. **No mDNS advertisement on the hub.** *(Task 1.2, 2026-12-20.)* The hub does not advertise `_oosst._tcp` and no other service type. Reason: this is the most conservative option. A hub that advertises `_oosst._tcp` lists itself and the other hubs, and no client needs to find a hub with mDNS now: a browser opens the hub by its address. `GET /api/v1/network` of the hub gives `mdns_state.reason` `hub_mode`. The hub browses `_oosst._tcp` only while `network.lan_enabled` and `network.mdns` are both true, as the responder of a station.

10. **Station list routes.** *(Task 1.2, 2026-12-20.)* `GET /api/v1/hub/stations` has the class `read`, because it only reads and a hub `viewer` sees the lanes in the grid. `POST /api/v1/hub/stations` `{url}` has the class `owner`, because it makes the hub connect to a new address. A station refuses both routes with 409 `not_supported_in_station_mode`, the same status as the hub refusals of decision 7. A wrong URL or an address that is not local gives 400 `invalid_args`. A failed connection gives 502 `station_unreachable`, a time-out gives 504 `station_timeout`, and a wrong answer gives 502 `station_invalid_answer` with a reason (docs/17 §4.9).

11. **Manual stations in a JSON file.** *(Task 1.2, 2026-12-20.)* The hub stores the stations that the user added in `hub-stations.v1.json` with `schema` `oosst.hub_stations.v1` (A12) in its library folder. Reason: the list is small and only the hub uses it, so the library schema of the stations does not change. Task 2.1 can move the list to a library table with the station tokens. The stations that mDNS finds are not stored.

12. **Station tokens in a JSON file, checked by the hub.** *(Task 2.1, 2026-12-20.)* The hub stores the station tokens in `hub-tokens.v1.json` with `schema` `oosst.hub_tokens.v1` (A12) next to the station list, with mode 600 on Unix. Reason: the hub is the only reader, and the stations keep only the hash of the token. The hub is a client of the station like a tablet: it pairs with the PIN of `POST /api/v1/pairing/complete` and gets the role that the owner of the station chose. A loopback peer is `owner` and the station does not read its token, so a hub on the same computer cannot see a revoke from a refused request. The new public route `GET /api/v1/pairing/me` checks the Bearer token for each peer. The hub calls it every 15 s and deletes a token that the station refuses with 401.

## Open questions
These go to `docs/design/21` (task 5.2), with the conservative default in use until the owner decides.
- Q-HUB-1 Who can use the hub UI from a tablet: the hub has its own pairing, with the roles `owner`, `coach` and `viewer`. Default: as on a station (FR-NET-003).
- Q-HUB-2 A station that is paired with a hub and with a local coach: both can send commands. Default: the station applies the commands in the order that it receives them, and each client sees the result.
- Q-HUB-3 Several hubs on one network. Default: allowed. Each hub pairs separately.

## Risks
- Wi-Fi at a range can be overloaded. The hub shows the connection state, the round-trip time and the gaps for each lane.
- mDNS can be blocked on managed networks. The user can add a station by its address.
