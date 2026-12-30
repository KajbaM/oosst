# Hub Specification

## Purpose
The range hub: the shooters, the live values, the ranking and the results of all lanes, and the start of the hub. The requirements FR-HUB-001 to FR-HUB-007 are in the open change `multi-station-hub`. Narrative: `docs/design/13-ui-ux-specification.md` §5.4 and `docs/design/17-api-and-protocol.md` §4.9.

## Requirements

### Requirement: FR-HUB-008 Shooter of each lane
The hub SHALL let the user type the name of the shooter for each selected lane before a new session, SHALL suggest its known shooters, and SHALL open the session of the lane with this shooter. One name SHALL give one shooter on all lanes and in the library of the hub. A refused session SHALL create no shooter on the lane.

Priority: S (Should) · Milestone: - · Ref: 13 §5.4, 17 §4.4, 17 §4.9 · Origin: project owner request, 2026-12-29

#### Scenario: Names on the results board
- **WHEN** the user types "Ana" for lane 1 and "Bor" for lane 2, leaves lanes 3 and 4 empty, and clicks "New session" (`web/e2e/hub.spec.ts`)
- **THEN** the results board shows "Ana" and "Bor" on lanes 1 and 2 and "–" on lanes 3 and 4

#### Scenario: One person on two lanes
- **WHEN** the range command has the names " Ana " and "ana" for two lanes, and both sessions end (`crates/oosst-station/tests/hub_collect.rs`)
- **THEN** both lanes have the shooter "Ana" with the same id, and the two collected sessions belong to the one shooter of the hub

#### Scenario: Next match
- **WHEN** a lane has a session of "Ana" and the user selects this lane (`web/src/hub/RangeBar.test.tsx`)
- **THEN** its name field shows "Ana", and a typed name replaces it until the lane gets a new session

#### Scenario: Refused session
- **WHEN** a lane with a running session gets `session.new` with a new shooter (`crates/oosst-station/tests/session_setup.rs`)
- **THEN** the lane refuses the session with 409 and has no new shooter

### Requirement: FR-HUB-009 Ranking of the lanes
The hub SHALL show a view with the ranking of the present sessions of the lanes for each discipline, in text that is readable on a screen on the range. The ranking SHALL use the selected decimal or integer scores. Equal totals SHALL follow the ISSF rule 6.15.1, and the view SHALL show the step that decided the place.

Priority: S (Should) · Milestone: - · Ref: 12 §7a, 13 §5.4 · Origin: project owner request, 2026-12-29

#### Scenario: Equal integer totals
- **WHEN** two lanes have the same integer total and lane 2 has one more inner ten (`crates/oosst-core/src/session/ranking.rs`, `web/src/hub/ranking.test.ts`)
- **THEN** lane 2 has place 1, and the row of lane 1 has place 2 with "by inner tens"

#### Scenario: Equal decimal totals
- **WHEN** two lanes have the same decimal total and the same series, lane 1 has more inner tens, and lane 2 has the better last shot
- **THEN** lane 2 has place 1, because the decimal rule does not use the inner tens

#### Scenario: Equal in all steps
- **WHEN** two lanes with place 2 are equal in all steps of the rule
- **THEN** both have place 2, and the next lane has place 4

#### Scenario: Two disciplines
- **WHEN** 3 lanes shoot air pistol and 1 lane shoots air rifle, and one air pistol lane has no shot
- **THEN** each discipline has its own ranking, and the lane without a shot has no place and is last

### Requirement: FR-HUB-010 Start of the hub without a terminal
The msi SHALL add the start menu entry "OOSST range hub", the Windows zip SHALL have a start file for the hub, and the `.deb` SHALL add an application menu entry for the hub.

Priority: S (Should) · Milestone: - · Ref: 14 §7 · Origin: project owner request, 2026-12-29

#### Scenario: Start menu of Windows
- **WHEN** the user installs the msi (`packaging/windows/msi-test.ps1`)
- **THEN** the start menu has "OOSST", "OOSST simulator" and "OOSST range hub", and an uninstall removes them

#### Scenario: Entries of the packages
- **WHEN** `cargo xtask package` makes the packages (`xtask/src/package.rs`)
- **THEN** the `.deb` has `oosst-hub.desktop` with `oosst-station --hub`, and the zip has `oosst-hub.cmd`

### Requirement: FR-HUB-011 Results of a day
The hub SHALL rank all sessions of a selected day, from its library and from the active lanes, with one ranking for each pair of discipline and session mode. The user SHALL be able to show only the best result of each shooter. The view SHALL show the number of sessions that the hub cannot read.

Priority: S (Should) · Milestone: - · Ref: 13 §5.4, 17 §4.5 · Origin: change `hub-day-results`, 2026-12-29

#### Scenario: Two relays
- **WHEN** a first relay ends, the hub has the copies, and a second relay shoots on the same lanes (`web/src/hub/dayModel.test.ts`)
- **THEN** the results of the day have the sessions of both relays in one ranking, with each session one time

#### Scenario: Ended session without a copy
- **WHEN** a session of a lane ends and the hub does not have its copy yet
- **THEN** its result stays in the ranking, and the copy replaces it without a second row

#### Scenario: Final and qualification
- **WHEN** a shooter has a qualification and a final of one discipline on the same day
- **THEN** each one is in its own ranking

#### Scenario: Best result
- **WHEN** a shooter has two sessions of one event, and the user selects "Only the best result of each shooter"
- **THEN** the ranking has the better session, and all sessions without a shooter stay

#### Scenario: Empty day
- **WHEN** the user selects a day without a session (`web/e2e/hub.spec.ts`)
- **THEN** the view tells that the day has no session with a scored shot

### Requirement: FR-HUB-012 Print and export of the results
The hub SHALL print the result list that it shows and SHALL save it as a CSV file, with a decimal point or a decimal comma. The print and the file SHALL have the same rows and the same order as the page. The file SHALL have the integer and the decimal totals, and the scores that decide the place.

Priority: S (Should) · Milestone: - · Ref: 13 §5.4, 16 §7 · Origin: change `hub-results-export`, 2026-12-29

#### Scenario: File of a day
- **WHEN** the user shows the results of a day and selects "Results (CSV)" (`web/e2e/hub.spec.ts`)
- **THEN** the browser saves `results-<day>.csv` with a header row and one row for each result, in the order of the ranking

#### Scenario: Decimal comma
- **WHEN** the user selects "Results (CSV, decimal comma)" and a shooter has the name "Ana; Novak" (`web/src/hub/ranking.test.ts`)
- **THEN** the file has a semicolon between the fields, "20,4" for a decimal total, and quotes around the name

#### Scenario: Lane without a shot
- **WHEN** a lane in the list has no scored shot
- **THEN** its row in the file has no place and is after the ranked rows

#### Scenario: Print
- **WHEN** the user prints the results
- **THEN** the paper has a title with the day and the list, and no controls

### Requirement: FR-HUB-013 Time left of each lane
Each lane tile of the hub SHALL show the time left in the phase of the lane, the state of a time window with its time, and a pause. The values SHALL come from the timer of the station. A lane without a connection SHALL show no time.

Priority: S (Should) · Milestone: - · Ref: 13 §5.4 · Origin: change `hub-time-left`, 2026-12-29

#### Scenario: Countdown
- **WHEN** a phase with a time limit runs on a lane (`web/e2e/hub.spec.ts`)
- **THEN** its tile shows the time left as `mm:ss`, and the time counts down

#### Scenario: Pause
- **WHEN** a lane is in a pause that stops the timer (`web/src/hub/TimeLeft.test.tsx`)
- **THEN** its tile shows "Session paused", and the time does not change

#### Scenario: Lost connection
- **WHEN** the connection to a lane is lost
- **THEN** its tile shows a dash in place of the time, and does not count down

### Requirement: FR-HUB-014 Shooter on the lane tile
Each lane tile of the hub SHALL show the name of the shooter of its session. A session without a shooter SHALL show "No shooter".

Priority: S (Should) · Milestone: - · Ref: 13 §5.4 · Origin: change `hub-tile-shooter`, 2026-12-29

#### Scenario: Names of the start list
- **WHEN** the range officer starts a new session on 4 lanes with a name for lanes 1 and 2 (`web/e2e/hub.spec.ts`)
- **THEN** the tiles of lanes 1 and 2 show these names, and the tiles of lanes 3 and 4 show "No shooter"

### Requirement: FR-HUB-015 Open the station of a lane
The hub SHALL give a link to the UI of each online station on its lane tile. The link SHALL work for a browser on the computer of the hub and for a browser on another device.

Priority: S (Should) · Milestone: - · Ref: 13 §5.4 · Origin: change `hub-open-lane`, 2026-12-29

#### Scenario: Open a lane
- **WHEN** the user clicks the name of the station on a tile (`web/e2e/hub.spec.ts`)
- **THEN** the Live view of this station opens in a new tab, and the hub stays open

#### Scenario: Station on the computer of the hub
- **WHEN** a tablet shows the hub, and a station has a loopback address on the hub (`web/src/hub/hubModel.test.ts`)
- **THEN** the link has the host name of the hub and the port of the station

### Requirement: FR-HUB-016 Wall display of the results
The hub SHALL show the results without controls in full screen, with the title and the time of day. A list that is longer than the screen SHALL turn its pages, so that each row shows completely without a user action.

Priority: S (Should) · Milestone: - · Ref: 13 §5.4 · Origin: change `hub-wall-display`, 2026-12-29

#### Scenario: Long list
- **WHEN** the wall display has more rows than the screen (`web/e2e/hub.spec.ts`, `web/src/hub/wallPages.test.ts`)
- **THEN** every 10 s it shows the next page, which starts with the first row that was not complete, and after the last row it starts again

#### Scenario: Short list
- **WHEN** all rows fit on the screen
- **THEN** the list does not move

#### Scenario: Close
- **WHEN** the user presses Escape or clicks the close button (`web/src/hub/WallDisplay.test.tsx`)
- **THEN** the view Results with its controls shows again

### Requirement: FR-HUB-017 Paste a start list
The hub SHALL fill the shooter fields of the selected lanes from a pasted list with one row for each lane. Rows that start with a lane number SHALL go to this lane; other rows SHALL go to the lanes in order. The hub SHALL show each name that has no selected lane.

Priority: S (Should) · Milestone: - · Ref: 13 §5.4 · Origin: change `hub-paste-names`, 2026-12-29

#### Scenario: Column of names
- **WHEN** the user copies a column with 3 names from a spreadsheet and pastes it into the field of the first of 2 selected lanes (`web/src/hub/RangeBar.test.tsx`)
- **THEN** the 2 fields have the first 2 names, and the page shows the third name as a name without a lane

#### Scenario: Lane numbers
- **WHEN** each pasted row starts with a lane number (`web/src/hub/rangeModel.test.ts`)
- **THEN** each name goes to the lane with this number, also when the rows are not in order

#### Scenario: One name
- **WHEN** the user pastes a text of one line
- **THEN** only the field of the paste changes

### Requirement: FR-HUB-018 Share image of the results
The hub SHALL make an image of the ranking of an event for social media, with the name of the competition, the event, the day, and the places, names and totals. The image SHALL follow the selected scores. The hub SHALL NOT send the image, and SHALL tell the user that it has the names of the shooters.

Priority: C (Could) · Milestone: - · Ref: 13 §5.4, 13 §6.5 · Origin: change `hub-results-image`, 2026-12-29

#### Scenario: Save the image
- **WHEN** the user clicks "Share image" in the view Results, types a name and clicks "Save image" (`web/e2e/hub.spec.ts`)
- **THEN** the browser saves `results-<day>.png`

#### Scenario: Long list
- **WHEN** the event has more results than fit into the image (`web/src/hub/resultsImage.test.ts`)
- **THEN** the image shows the best results and the number of the other results

#### Scenario: More than one event
- **WHEN** the view has more than one event
- **THEN** the user selects the event of the image

### Requirement: FR-HUB-019 Range hub on a tablet and a phone
On a touch screen (`pointer: coarse`), each interactive control of the hub SHALL have a hit target of 44 px or more in width and height. The page SHALL have no horizontal scroll from a width of 390 px.

Priority: S (Should) · Milestone: - · Ref: 13 §5.4, 13 §11 · Origin: change `hub-touch`, 2026-12-29

#### Scenario: Tablet and phone
- **WHEN** the user opens the views Lanes, Results, History and Settings on a touch screen of 820×1180 px and of 390×844 px (`web/e2e/hub.spec.ts`)
- **THEN** each visible control is at least 44 × 44 px (a check box counts its label), and the page has no horizontal scroll

### Requirement: FR-HUB-020 Setup of a new session only when the lanes can get one
The hub SHALL show the preset, the start list and the command New session in one part of the range bar. This part SHALL be open while at least one lane is selected and no selected lane has a running or paused session, and else closed. The user SHALL be able to open and close it; this choice SHALL stay until the condition changes.

Priority: S (Should) · Milestone: - · Ref: 13 §5.4 · Origin: change `hub-setup-fold`, 2026-12-29

#### Scenario: Start of a relay
- **WHEN** the user opens a new session on 4 lanes and clicks "Start" (`web/e2e/hub.spec.ts`)
- **THEN** the part with the preset and the names is open before the start and closed after it, and the bar still has the commands Start, Next phase, Pause, Resume and End

#### Scenario: Choice of the user
- **WHEN** a selected lane runs a session and the user opens the part (`web/src/hub/RangeBar.test.tsx`)
- **THEN** the part stays open while the selected lanes run

### Requirement: FR-HUB-021 A silent lane does not hold the other lanes
A lane that does not answer a range command SHALL lock the commands of the hub for at most 1 s. The hub SHALL then tell that a lane did not answer, and SHALL send the next command to the other lanes. The hub SHALL send a lane no command while the lane still owes the answer of an earlier one, and SHALL show this lane with the reason.

Priority: M (Must) · Milestone: - · Ref: 13 §5.4, 17 §4.9 · Origin: change `hub-silent-lane`, 2026-12-29

#### Scenario: Lane without an answer
- **WHEN** a range command goes to a good lane and to a lane that accepts the connection and never answers, and the next command goes to both before the time-out (`crates/oosst-station/src/hub_range_tests.rs`)
- **THEN** the good lane applies both commands, and the silent lane gets only the first one and has the reason `lane_busy`

#### Scenario: Buttons of the range bar
- **WHEN** the answer of the hub takes longer than 1 s and the user sends the next command (`web/src/hub/RangeBar.test.tsx`)
- **THEN** the bar tells that a lane did not answer yet, takes the next command, and shows only the result of the newest command

### Requirement: FR-HUB-022 A lane without power does not hold the results
When the computer of a lane does not answer for 15 s, the hub SHALL end each connection to it. A download of a session that stops in this way SHALL NOT hold the collection of the other lanes for longer than that, and the hub SHALL try it again when the lane is back.

Priority: S (Should) · Milestone: - · Ref: 17 §4.9 · Origin: change `hub-lane-gone`, 2026-12-29

#### Scenario: Limit of a connection
- **WHEN** the hub opens a connection to a lane (`crates/oosst-station/src/connections.rs`)
- **THEN** the system ends the connection after 15 s without an answer

#### Scenario: Power loss during the download
- **WHEN** lane 1 loses its power while the hub downloads its session, and lane 2 ends its session (manual test with two network name spaces)
- **THEN** the hub has the session of lane 2 not later than 30 s after the power loss

### Requirement: FR-HUB-023 Reason of a lane that did not do a range command
After a range command, the tile of each lane that did not apply it SHALL show one of these: "Refused" with the reason of the station, "Not sent" when the hub sent nothing to the lane, or "No answer" when the hub does not know if the lane did the command.

Priority: S (Should) · Milestone: - · Ref: 13 §5.4, 17 §4.9

#### Scenario: Three reasons
- **WHEN** one lane answers with the status 409, one lane is not paired, and one lane does not answer in time (`web/src/hub/rangeModel.test.ts`)
- **THEN** the tiles show "Refused", "Not sent" and "No answer", each with its reason

#### Scenario: Lane that stopped
- **WHEN** the program of a lane stops and the user sends a command to it (`web/e2e/hub.spec.ts`)
- **THEN** the tile shows "No answer:" and the reason

### Requirement: FR-HUB-024 Lost camera or microphone of a lane
The tile of a connected lane SHALL tell within 3 s after the station of the lane detects it that the camera or the microphone of the lane is lost or is not connected. The text SHALL go away when the device gives data again. A session that uses the simulator SHALL show no such text.

Priority: S (Should) · Milestone: - · Ref: 13 §5.4, 17 §3.8

#### Scenario: Camera disconnects during a session
- **WHEN** the camera of one of 4 lanes disconnects for 4 s (`web/e2e/hub.spec.ts`)
- **THEN** only the tile of this lane shows "Camera lost", and the text goes away after the camera is back

#### Scenario: State of a device
- **WHEN** no capture runs and the selected device is not connected (`fr_hub_024_condition_of_a_device`)
- **THEN** the state is `missing`; it is `lost` when the station wants data from the device and gets none

#### Scenario: Old state
- **WHEN** the hub has no connection to the lane (`web/src/hub/hubModel.test.ts`)
- **THEN** the tile shows the connection state and no device text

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

### Requirement: FR-HUB-026 Simulated results in their own event
The hub SHALL put each session with the simulator in its own event, and the text of this event SHALL contain the word "simulator". The results board, the ranking, the results CSV, the print and the results image SHALL use this event.

Priority: S (Should) · Milestone: - · Ref: 13 §5.4 · Origin: change `hub-simulator-results`, 2026-12-30

#### Scenario: Simulator on one lane
- **WHEN** lane 1 has a camera session with the total 100.0, and lane 2 has a simulator session of the same discipline with the total 109.0
- **THEN** lane 1 has place 1 in "10 m Air Pistol", and lane 2 has place 1 in "10 m Air Pistol · simulator"

#### Scenario: Best result of a shooter
- **WHEN** a shooter has a camera session and a better simulator session on one day, and "Only the best result of each shooter" is on
- **THEN** the results of the day show both sessions, each in its own event

### Requirement: FR-HUB-027 Readable tiles and results
The tile of a lane SHALL show the black area of the target, and the complete mark of the last shot when this shot is on the card outside of the black area. The ranking of the present sessions SHALL leave out a lane without a session, SHALL tell when no lane has a session, and SHALL keep the total on the screen of a phone.

Priority: S (Should) · Milestone: - · Ref: 13 §5.4 · Origin: change `hub-readable`, 2026-12-30

#### Scenario: Shot in the black area
- **WHEN** the last shot of a lane is a ten (`web/src/hub/hubModel.test.ts`)
- **THEN** the tile shows the black area and a part of the card around it, with the same size for each such shot

#### Scenario: Shot outside of the black area
- **WHEN** the last shot is on the edge of the card
- **THEN** the complete mark of the shot is in the tile

#### Scenario: Lane without a session
- **WHEN** one lane has a session that waits for Start, one lane has no session, and one lane has no connection since the start of the page (`web/src/hub/ResultsView.test.tsx`)
- **THEN** the view Results shows one table with one row

#### Scenario: Ranking on a phone
- **WHEN** the view Results shows at a width of 390 px (`web/e2e/hub.spec.ts`)
- **THEN** the complete total of each row is on the screen, and the other columns scroll to the side below it
