## Why
A range officer or a coach at a range with several lanes must see all lanes at one time and must start a match on all lanes together. Today each station is alone: the coach opens one browser tab for each station, and each station starts its own match. The project owner accepted the hub design on 2026-12-15. It is topology C of `docs/design/14` §7, which the station already prepares with the station id, the lane number and the mDNS advertisement (FR-NET-004).

## What Changes
- Add a hub mode: `oosst-station --hub` starts without camera and audio, owns no shooting session and serves the hub UI (new capability `hub`, FR-HUB-001).
- The hub finds the stations through mDNS `_oosst._tcp`, and the user can add a station by its address (FR-HUB-002).
- The hub pairs with each station as a `coach` client and keeps one token for each station id (FR-HUB-003).
- The hub UI shows a grid of the live targets and scores of all lanes. The hub relays the channels of each station to the browser, with the sequence numbers and the `gap` messages of the station (A6) (FR-HUB-004).
- The hub sends range commands to the selected lanes: start the preparation, the sighting and the match, pause and stop. Each station applies the command in its session actor (A5). The hub shows each lane that did not accept the command (FR-HUB-005).
- The hub shows a results board of all lanes (FR-HUB-006).
- The hub copies the `.oosst` files of the finished sessions of each lane into its own library (FR-HUB-007).
- NFR-SEC-002 (modified): a hub connects only to the stations that it found or that the user added, and only to a loopback, private or link-local address. A station still opens no outbound connection (ADR-023, accepted 2026-12-20).
- The hub measures the clock offset of each station with the ping/pong of FR-NET-005. A synchronised start has a tolerance of 100 ms.
- Later, not in this change: the rejection of neighbour shots with the shot times of the other lanes, which needs about 1 ms synchronisation.

## Impact
Capabilities: new `hub`; modified `nfr-security` (NFR-SEC-002, ADR-023). Network: no change to the station protocol is expected; the hub is a client of each station. If the range commands need a new command or role, the change adds a delta spec of `network` (docs/17 §3.7). Code: a hub module in `oosst-station`, a hub view in `web/`. Milestone: M12 lists the multi-station dashboard; the project owner decides if the hub moves before M10 and M11 (`docs/design/20`).
