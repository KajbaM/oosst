## ADDED Requirements

### Requirement: FR-PAR-019 Station lane / firing-point name and number, shown in the UI and…
The system SHALL satisfy this requirement: Station **lane / firing-point** name and number, shown in the UI and stored with sessions (prepares for multi-station).

Priority: S (Should) · Milestone: M7 · Ref: 14 §7 · Origin: `oosst-spec/docs/03-scatt-feature-parity.md`

#### Scenario: Lane in the UI
- **WHEN** `station.lane_name` is "Lane A" and `station.lane_number` is 3
- **THEN** the top bar of every client shows "Lane A · 3", and `welcome.data.station` has the name and the number

#### Scenario: Default lane name
- **WHEN** `station.lane_name` is null
- **THEN** the station uses the host name as the lane name

#### Scenario: Lane stored with the session
- **WHEN** a session starts
- **THEN** the session stores the lane name and number of that time, and History shows them for the session after a later lane change
