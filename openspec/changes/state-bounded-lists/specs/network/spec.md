## ADDED Requirements

### Requirement: FR-NET-011 Bounded episode and sound event lists in the session snapshot
The `state` message, the `welcome` snapshot and the `snapshot` reply SHALL carry at most the last 20 `episodes` and the last 20 `sound_events` of the live session, with `episodes_offset` and `sound_events_offset`. `GET /api/v1/session` SHALL keep the full lists. The UI SHALL keep the older sound events of the live session in its sound log.

Priority: S (Should) · Milestone: M9 · Ref: 17 §3.4 · Origin: OpenSpec change state-bounded-lists

#### Scenario: A long session sends bounded lists
- **WHEN** a live session has 30 closed episodes and 25 sound events, and a client receives the next `state` message
- **THEN** `episodes` has the episodes 11 to 30 in their time order with `episodes_offset` 10, and `sound_events` has the sound events 6 to 25 with `sound_events_offset` 5

#### Scenario: A short session sends the full lists
- **WHEN** a live session has 12 episodes and 8 sound events, and a client receives the next `state` message
- **THEN** `episodes` has the 12 episodes, `sound_events` has the 8 sound events, and both offsets are 0

#### Scenario: REST keeps the full lists
- **WHEN** a client calls `GET /api/v1/session` during a live session with 30 episodes and 25 sound events
- **THEN** the response has the 30 episodes and the 25 sound events, and both offsets are 0

#### Scenario: The UI keeps its sound log
- **WHEN** the sound log of the UI shows 25 sound events of the live session, and a `state` message with the last 20 sound events arrives
- **THEN** the sound log still shows the 25 sound events

#### Scenario: The lists of a state message do not grow with the session
- **WHEN** an actor-level session reaches 300 shots and then 900 shots with the same shot cycle
- **THEN** the JSON length of `shots`, `episodes` and `sound_events` together in the `state` message at 900 shots is at most 10 % larger than at 300 shots
