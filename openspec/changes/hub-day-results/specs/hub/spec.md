## ADDED Requirements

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
