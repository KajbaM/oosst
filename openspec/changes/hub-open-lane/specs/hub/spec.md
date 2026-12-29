## ADDED Requirements

### Requirement: FR-HUB-015 Open the station of a lane
The hub SHALL give a link to the UI of each online station on its lane tile. The link SHALL work for a browser on the computer of the hub and for a browser on another device.

Priority: S (Should) · Milestone: - · Ref: 13 §5.4 · Origin: change `hub-open-lane`, 2026-12-29

#### Scenario: Open a lane
- **WHEN** the user clicks the name of the station on a tile (`web/e2e/hub.spec.ts`)
- **THEN** the Live view of this station opens in a new tab, and the hub stays open

#### Scenario: Station on the computer of the hub
- **WHEN** a tablet shows the hub, and a station has a loopback address on the hub (`web/src/hub/hubModel.test.ts`)
- **THEN** the link has the host name of the hub and the port of the station
