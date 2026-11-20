# Replay Specification

## Purpose
Requirements for replay. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: FR-REP-001 Session selection
The system SHALL satisfy this requirement: Session selection: locked to the running session by default, with a browse switch; otherwise any session.

Priority: M (Must) · Milestone: M5 · Ref: 13 §6 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Locked to the running session
- **WHEN** a session is running and the user opens Replay
- **THEN** Replay shows the running session, and a Browse switch lets the user pick another session without stopping the running one

#### Scenario: Scope filters
- **WHEN** the user filters by discipline, mode and date range
- **THEN** the session list shows only the matching sessions

### Requirement: FR-REP-002 Shot replay
The system SHALL satisfy this requirement: Shot replay: ghost plus progressive trace, transport (±sample, ±100 ms, jump to shot), speeds 0.1–4×, loop window, colour modes.

Priority: M (Must) · Milestone: M5 · Ref: 13 §6.1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Next shot without the list
- **WHEN** the user replays shot 3 of a saved session in History and presses Next shot or the next-shot key
- **THEN** the replay loads the next valid shot, the list selects its row and scrolls it into view

#### Scenario: Previous shot at the start
- **WHEN** the first valid shot is selected
- **THEN** Previous shot is disabled and the key does nothing

#### Scenario: Deleted shots are skipped
- **WHEN** the next shot in time is deleted
- **THEN** Next shot goes to the next valid shot

### Requirement: FR-REP-008 Delete a saved session from History
The system SHALL let the user delete a saved session from History. The system SHALL ask for confirmation, hide the session at once, offer undo for 10 s, and then delete the session with its shots, streams and audit entries. The system SHALL refuse to delete the running or paused session.

Priority: S (Should) · Milestone: M5 · Ref: 16 §4.3, §4.6 · Origin: OpenSpec change history-shot-navigation

#### Scenario: Delete with undo
- **WHEN** the user deletes a saved session and confirms
- **THEN** the session leaves the History list, a toast offers undo for 10 s, and after 10 s the library has no rows of that session

#### Scenario: Undo restores the session
- **WHEN** the user presses Undo within 10 s
- **THEN** the session is back in the list with all shots and traces

#### Scenario: Cancel keeps the session
- **WHEN** the user cancels the confirmation
- **THEN** nothing changes

#### Scenario: Running session is protected
- **WHEN** the user tries to delete the running or paused session
- **THEN** the station refuses the request with 409 and the UI shows the reason

#### Scenario: Crash during the undo window
- **WHEN** the station stops during the undo window
- **THEN** the session is deleted at the next start

### Requirement: FR-REP-009 Shot tables keep actions and direction visible
The system SHALL show every shot table with the docs/13 §5.3 column set, including the 8-way direction arrow, and SHALL keep the row action column visible while the other columns scroll horizontally.

Priority: M (Must) · Milestone: M5 · Ref: 13 §5.3 · Origin: OpenSpec change history-shot-navigation

#### Scenario: Replay stays visible
- **WHEN** a shot table has more columns than the panel width
- **THEN** the Replay button of each row stays visible at the right edge while the user scrolls the other columns

#### Scenario: Direction arrow in History
- **WHEN** the History shot table shows a shot at x = 3 mm and y = 3 mm
- **THEN** the D column shows the up-right arrow, the same glyph that the Live table shows for that shot

#### Scenario: Same columns in Live and History
- **WHEN** the user chooses shot table columns
- **THEN** Live and History use the same column definitions and rendering

### Requirement: FR-REP-003 Synchronised timeline lanes (distance, X/Y, speed, audio) with zoom,…
The History shot view SHALL show the lanes distance from the centre, X/Y, speed and audio envelope on one time axis relative to the shot. A zoom or a pan on one lane SHALL change every lane. The replay playhead SHALL be a line on every lane. A drag on a lane SHALL select a brush window (FR-MET-010).

Priority: M (Must) · Milestone: M8 · Ref: 13 §6.2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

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
