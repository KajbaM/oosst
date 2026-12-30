## ADDED Requirements

### Requirement: FR-HUB-026 Simulated results in their own event
The hub SHALL put each session with the simulator in its own event, and the text of this event SHALL contain the word "simulator". The results board, the ranking, the results CSV, the print and the results image SHALL use this event.

Priority: S (Should) · Milestone: - · Ref: 13 §5.4 · Origin: change `hub-simulator-results`, 2026-12-30

#### Scenario: Simulator on one lane
- **WHEN** lane 1 has a camera session with the total 100.0, and lane 2 has a simulator session of the same discipline with the total 109.0
- **THEN** lane 1 has place 1 in "10 m Air Pistol", and lane 2 has place 1 in "10 m Air Pistol · simulator"

#### Scenario: Best result of a shooter
- **WHEN** a shooter has a camera session and a better simulator session on one day, and "Only the best result of each shooter" is on
- **THEN** the results of the day show both sessions, each in its own event
