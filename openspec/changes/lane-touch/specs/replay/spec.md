## MODIFIED Requirements

### Requirement: FR-REP-003 Synchronised timeline lanes
The History shot view SHALL show the lanes distance from the centre, X/Y, speed and audio envelope on one time axis relative to the shot. A zoom or a pan on one lane SHALL change every lane. The replay playhead SHALL be a line on every lane. A drag on a lane SHALL select a brush window (FR-MET-010).

Priority: M (Must) · Milestone: M8 · Ref: 13 §6.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Synchronised zoom and reset
- **WHEN** the user zooms in on the speed lane, or pans it
- **THEN** the distance, X/Y and audio lanes show the same time range
- **AND WHEN** the user selects "Reset lane zoom"
- **THEN** every lane shows the full recorded window

#### Scenario: Playhead on the lanes
- **WHEN** the shot replay plays or the user steps it
- **THEN** each lane shows a line at the playhead time

#### Scenario: Distance lane references
- **WHEN** the distance lane shows a shot on the 10 m Air Rifle target
- **THEN** it has the ring reference lines of the live distance graph (the largest distance that still scores 10 and 9, from the core) with their score labels, and a marker at the shot time

#### Scenario: Audio lane
- **WHEN** the stored session has an audio envelope stream
- **THEN** the audio lane shows the envelope level in dBFS over the shot window, with a marker at each sound onset and the decision (accepted or the rejection reason)
- **AND WHEN** the session has no audio envelope
- **THEN** the audio lane says that no audio is recorded

#### Scenario: Shot detail audio
- **WHEN** a client reads `GET /api/v1/history/sessions/{id}/shots/{number}`
- **THEN** the response has `audio` with `envelope` (time and level in dBFS, at most one point per 10 ms) and `events` (onset time and decision) for the shot window, or `audio` = `null` when the session has no audio envelope

#### Scenario: Zoom during a session
- **WHEN** the user zooms the lanes of a shot while the session runs (`web/e2e/timelineLanes.spec.ts`)
- **THEN** the lanes keep the zoom when History reads the session again

#### Scenario: Mouse buttons on a lane
- **WHEN** the user clicks a lane with the middle or the right mouse button (`web/e2e/timelineLanes.spec.ts`)
- **THEN** the replay does not move, and a click with the main button moves it
