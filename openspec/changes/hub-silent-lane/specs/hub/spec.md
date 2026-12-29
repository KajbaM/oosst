## ADDED Requirements

### Requirement: FR-HUB-021 A silent lane does not hold the other lanes
A lane that does not answer a range command SHALL lock the commands of the hub for at most 1 s. The hub SHALL then tell that a lane did not answer, and SHALL send the next command to the other lanes. The hub SHALL send a lane no command while the lane still owes the answer of an earlier one, and SHALL show this lane with the reason.

Priority: M (Must) · Milestone: - · Ref: 13 §5.4, 17 §4.9 · Origin: change `hub-silent-lane`, 2026-12-29

#### Scenario: Lane without an answer
- **WHEN** a range command goes to a good lane and to a lane that accepts the connection and never answers, and the next command goes to both before the time-out (`crates/oosst-station/src/hub_range_tests.rs`)
- **THEN** the good lane applies both commands, and the silent lane gets only the first one and has the reason `lane_busy`

#### Scenario: Buttons of the range bar
- **WHEN** the answer of the hub takes longer than 1 s and the user sends the next command (`web/src/hub/RangeBar.test.tsx`)
- **THEN** the bar tells that a lane did not answer yet, takes the next command, and shows only the result of the newest command
