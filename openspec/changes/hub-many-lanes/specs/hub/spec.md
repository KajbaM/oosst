# Range hub

## ADDED Requirements

### Requirement: FR-HUB-025 Overview of many lanes
The hub SHALL show the tiles of 20 lanes in a browser window of 1920×950 px without a scroll. Above the range commands, the hub SHALL list each lane that lost its connection, its camera or its microphone since the start of the page, and a click on the lane SHALL show its tile.

Priority: S (Should) · Milestone: - · Ref: 13 §5.4

#### Scenario: 20 lanes
- **WHEN** 20 lanes are connected and the window has 1920×950 px (`web/e2e/hub.spec.ts`)
- **THEN** the complete last tile is in the window

#### Scenario: Lane below the edge of the screen
- **WHEN** the camera of lane 17 is lost and its tile is not in the window (`web/e2e/hub.spec.ts`)
- **THEN** the list has "Lane 17: camera lost", a click shows the tile, and the list goes away when the camera is back

#### Scenario: Lane that is off
- **WHEN** a lane was not connected since the start of the page (`web/src/hub/hubModel.test.ts`)
- **THEN** the list does not have this lane
