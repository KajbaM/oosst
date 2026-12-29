## ADDED Requirements

### Requirement: FR-HUB-022 A lane without power does not hold the results
When the computer of a lane does not answer for 15 s, the hub SHALL end each connection to it. A download of a session that stops in this way SHALL NOT hold the collection of the other lanes for longer than that, and the hub SHALL try it again when the lane is back.

Priority: S (Should) · Milestone: - · Ref: 17 §4.9 · Origin: change `hub-lane-gone`, 2026-12-29

#### Scenario: Limit of a connection
- **WHEN** the hub opens a connection to a lane (`crates/oosst-station/src/connections.rs`)
- **THEN** the system ends the connection after 15 s without an answer

#### Scenario: Power loss during the download
- **WHEN** lane 1 loses its power while the hub downloads its session, and lane 2 ends its session (manual test with two network name spaces)
- **THEN** the hub has the session of lane 2 not later than 30 s after the power loss
