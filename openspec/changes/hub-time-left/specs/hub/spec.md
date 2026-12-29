## ADDED Requirements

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
