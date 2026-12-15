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

## Open questions
These go to `docs/design/21` (task 5.2), with the conservative default in use until the owner decides.
- Q-HUB-1 Who can use the hub UI from a tablet: the hub has its own pairing, with the roles `owner`, `coach` and `viewer`. Default: as on a station (FR-NET-003).
- Q-HUB-2 A station that is paired with a hub and with a local coach: both can send commands. Default: the station applies the commands in the order that it receives them, and each client sees the result.
- Q-HUB-3 Several hubs on one network. Default: allowed. Each hub pairs separately.

## Risks
- Wi-Fi at a range can be overloaded. The hub shows the connection state, the round-trip time and the gaps for each lane.
- mDNS can be blocked on managed networks. The user can add a station by its address.
