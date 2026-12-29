## ADDED Requirements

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
