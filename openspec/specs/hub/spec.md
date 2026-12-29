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
