# Sessions Specification

## Purpose
The session lifecycle: create, start, pause, end, discard and recovery, shot kinds and statuses, series, undo and the session details. Narrative: `docs/design/12-sessions-modes-and-workflow.md` §1, §2, §4 and §8.

## Requirements

### Requirement: FR-SES-001 Sessions never start automatically
The station SHALL create a session only when a client confirms the New session dialog (`POST /api/v1/session`) with a preset and overrides, or selects "Try a demo" (FR-UI-010). A preset with `start: auto` SHALL start the session at that creation; any other preset SHALL wait in CREATED for Start.

Priority: M (Must) · Milestone: M5 · Ref: 12 §1, 13 §4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a client creates a session with the default preset, and another client creates a session with the preset `issf_10m_ap_qualification`
- **THEN** the default preset is `free_training` and its session is `running` at once, and the qualification session is `created` with Start and Cancel available

#### Scenario: New session takes all overrides
- **WHEN** the user starts a session with a shooter, an equipment profile, a discipline and a projectile override
- **THEN** the session row stores each value and the session actor uses them, and the New session dialog has no fire mode field

#### Scenario: Session never starts automatically
- **WHEN** the station starts or a device reconnects
- **THEN** no session is created until the user confirms the New session dialog or selects "Try a demo"

#### Scenario: Refused setup creates no session
- **WHEN** a client sends `POST /api/v1/session` with an unknown shooter, an archived shooter, an unknown equipment id, an unknown discipline id or the removed field `fire_mode`
- **THEN** the station answers 400 or 422 with the reason (for `fire_mode`: 400 `invalid_args` with `details.field` `fire_mode` and a message that the station labels each shot), and `GET /api/v1/session` still has the status `idle`

#### Scenario: Default session preset
- **WHEN** the user sets "Default session preset" to a custom preset and opens the New session dialog
- **THEN** the dialog has this preset selected, and `POST /api/v1/session` without `preset` uses it too

#### Scenario: State message while the dialog is open
- **WHEN** the user selects a target in the New session dialog and a state message of the ended session comes (`web/e2e/live.spec.ts`)
- **THEN** the dialog keeps the selected target

#### Scenario: The camera is the first choice
- **WHEN** the user opens the New session dialog, also after a session with the simulator (`web/e2e/live.spec.ts`)
- **THEN** the input source is "Camera", and "Simulator" is the second choice

#### Scenario: The optional fields are closed
- **WHEN** the user opens the New session dialog in a new browser at 1366×768 (`web/e2e/responsive.spec.ts`)
- **THEN** the input source, the target, the mode, the session name and "Create session" are in view without a scroll, and "More details" has the shooter, the equipment profile, the discipline, the notes, the tags and the conditions

#### Scenario: The dialog names what a camera session needs
- **WHEN** the input source is "Camera", no camera is selected and the target has no calibration (`web/e2e/live.spec.ts`, `web/src/SessionInputSource.test.ts`)
- **THEN** the dialog shows one line for each of the two items before the user creates the session, "Select camera" opens the Camera settings, "Calibrate" opens the Calibration settings, and the simulator shows no such line

### Requirement: FR-SES-002 Lifecycle CREATED / RUNNING / PAUSED / ENDED / RECOVERED (terminal)
The session engine SHALL allow only the transitions of docs/12 §2 between CREATED, RUNNING, PAUSED, ENDED and RECOVERED. Cancel SHALL be possible only from CREATED. Discard SHALL need a confirmation and SHALL delete the session only after a 10 s undo window.

Priority: M (Must) · Milestone: M4 · Ref: 12 §2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a client sends End or Resume in CREATED, Start or Cancel in RUNNING, or Pause in PAUSED
- **THEN** the engine refuses each command with an invalid-transition error, and Start, Pause, Resume and End in this order give ENDED

#### Scenario: Cancel from CREATED
- **WHEN** the user cancels a session in CREATED
- **THEN** the session status becomes `idle`, the session id is cleared, the stored session is deleted, and Start is refused

#### Scenario: Discard with undo window
- **WHEN** the user discards an ended session without the confirmation, then with the confirmation, then selects Undo before 10 s
- **THEN** the station refuses the first discard, the second gives the status `discarded` with the delete time 10 s later, and Undo gives `ended` again; a discard that is not undone deletes the session after 10 s, and Undo is then refused

#### Scenario: Recovered status
- **WHEN** a paused session is marked recovered after a crash
- **THEN** the status is RECOVERED, and the open pause ends at the time of the mark

#### Scenario: Stop of the station during a pause
- **WHEN** the station stops while a session is paused, and then starts again
- **THEN** the stored session is `recovered`, and its stored pause and phase end at the last stored time of the session

#### Scenario: New session while a session waits for Start
- **WHEN** a match waits for Start, and a client makes a new session
- **THEN** the station deletes the session that did not start, and the new session is the current one

### Requirement: FR-SES-003 Pause with shot rejection and a timer stop
While a session is paused, the engine SHALL reject each shot with the reason `paused` and SHALL stop the session active time and the phase timer. The setting `session.pause_stops_timer` false, or the preset, SHALL keep the phase timer running.

Priority: M (Must) · Milestone: M4 · Ref: 12 §2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a 10 m air pistol qualification is paused at 100 s of the match phase for 3600 s, and a shot arrives while it is paused
- **THEN** the shot is rejected with `paused`, the remaining phase time stays at 4410 s, the active time stays at 100 s, the phase ends at 8110 s, and the summary has 1 `paused` rejection, the active time 4510 s, the paused time 3600 s and the non-conformity "paused timed match"

#### Scenario: Pause in the live view (E2E-05)
- **WHEN** the user selects Pause session and the simulator fires a shot
- **THEN** the station answers 409 with `paused`, the session has no shot and 1 `paused` rejection, the Rejected shots list shows "Paused", and `elapsed_us` and the shown clock do not change until Resume

#### Scenario: Timers keep running when configured
- **WHEN** `session.pause_stops_timer` is false and the session is paused during the match phase
- **THEN** shots are still rejected with `paused`, and the phase ends by time at the unchanged phase end

### Requirement: FR-SES-004 End-of-session summary
When a session ends, the Live view SHALL show the End of session summary with the totals per shot kind, the group statistics and the metric averages, or the holds of a session without shots. Discard in the summary SHALL show a toast with Undo for 10 s.

Priority: M (Must) · Milestone: M5 · Ref: 12 §7 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a free-training session with 10 shots ends, the user selects Discard session in the summary and then Undo discard in the toast "Session discarded" (E2E-01)
- **THEN** the dialog "End of session summary" shows the practice total, the toast shows the Undo button, and after Undo the session is `ended` again

#### Scenario: Summary shows metrics and group statistics
- **WHEN** the user ends a session
- **THEN** the summary shows metric averages and group statistics per series and for the session

#### Scenario: Group statistics of two targets
- **WHEN** a session with shots on two targets ends (`web/src/GroupStatistics.test.ts`)
- **THEN** the summary has one session row and one set of aim values for each target, with the name of the target

#### Scenario: Names of the stages
- **WHEN** a match with a precision stage and a rapid stage ends (`web/src/shotNumbering.test.ts`)
- **THEN** the summary and the report name each series with its stage, for example "Phase 3 (Precision stage), Match series 1"

#### Scenario: Session without shots
- **WHEN** a session of the hold drill ends with 7 stored holds and no shot (`web/src/sessionSummary.test.tsx`)
- **THEN** the summary has no empty table of totals, and it lists each hold with its duration, hold radius, hold ratio and sway frequency (FR-MET-008)

#### Scenario: Session with only sighters
- **WHEN** a free training ends with 10 sighters and no other shot (`web/src/sessionSummary.test.tsx`)
- **THEN** the summary tells that sighters are not a result, and that the session has no value in Progress (FR-HIST-003)

#### Scenario: Countdown of the discard
- **WHEN** the user discards a session and the station sends no state message for 4 s (`web/src/Notifications.test.tsx`)
- **THEN** the toast counts from 10 s to 6 s, and the next state message sets the time of the station

### Requirement: FR-SES-005 Shot kinds, statuses and the out-of-window flag
Each shot SHALL have a kind (match, sighter, practice, calibration) and a status (valid, deleted, excluded, unscored). A shot outside a series window SHALL get the `out_of_window` flag and the policy of its phase (`flag`, `zero`, `reject`). In free training the sighter toggle SHALL mark the next shots as sighters; `session.start_with_sighters` (default on) sets it at the start.

Priority: M (Must) · Milestone: M4 · Ref: 12 §1, §3.1, §4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a 25 m precision stage gets a shot at 190 s before the series window opens, with the policy `flag`, `zero` or `reject`
- **THEN** with `flag` the shot has `out_of_window` and a sixth shot in the five-shot window has `out_of_window` and counts 9, with `zero` the shot has `out_of_window`, status valid, the counted values 0 and the real score 7, and with `reject` the engine creates no shot and counts one `out_of_window` rejection

#### Scenario: Sighter toggle in free training
- **WHEN** the user switches the sighter toggle on before a shot and off before the next shot in free training
- **THEN** the first shot is sighter number 1 and the second is practice number 2, and in a match preset the toggle is refused

#### Scenario: Excluded status is produced
- **WHEN** the user excludes a shot from statistics
- **THEN** the shot gets status excluded, it does not count in totals or statistics, it stays visible in the shot table, the user can include it again, and each change writes an audit entry

#### Scenario: Out-of-window policies
- **WHEN** a shot comes outside a series window
- **THEN** `flag` keeps the score, `zero` counts 0 and keeps the real score, and `reject` creates no shot

#### Scenario: Metrics after an exclusion in History
- **WHEN** the user excludes a shot of a saved session, includes it again or changes its kind
- **THEN** the stored metrics of all shots are equal to the metrics of a recompute of the changed session with the same control time

#### Scenario: Metrics after an exclusion in Live
- **WHEN** the user excludes a shot of the live session (`web/e2e/live.spec.ts`)
- **THEN** the shot table shows the new metric values of the other shots without a new shot

#### Scenario: Excluded shot on the target
- **WHEN** the user excludes a shot and the target shows all shots with the group overlay (`web/e2e/live.spec.ts`)
- **THEN** the shot stays on the target, and the mean point of impact, the group circles and the session graphs do not use it

#### Scenario: Shot choice of the target in a new session
- **WHEN** the user selects shot 1 on the target and a new session starts (`web/e2e/live.spec.ts`)
- **THEN** the target shows the last shot of the new session

#### Scenario: Sighter switch at the shot time
- **WHEN** the user switches sighters on at 2 s and off at 4 s in free training, and then the decisions of shots at 1 s, 3 s and 5 s come
- **THEN** the shots are practice, sighter and practice

#### Scenario: Free training starts with sighters
- **WHEN** a free training session starts with the default settings, gets one shot, the user switches the sighters off, and a second shot comes
- **THEN** the first shot is a sighter and the second is practice; with `session.start_with_sighters` off the first shot is practice, and in a match preset the setting has no effect

#### Scenario: Mark in the shot list
- **WHEN** a session has a shot outside its window with the policy `flag` or `zero`
- **THEN** the shot list shows the mark "Outside" at the shot, and the tooltip tells that it counts with its score, or that it counts as 0

### Requirement: FR-SES-006 Undo, restore and delete with audit
The engine SHALL soft-delete the last valid shot on Undo, delete any shot on Delete and give a deleted shot back on Restore, with an audit entry for each change. Deleted shots SHALL have no display number, and the later shots SHALL be renumbered.

Priority: M (Must) · Milestone: M4 · Ref: 12 §4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a free-training session has 12 shots, the user deletes shot 3, presses Undo and then restores shot 3
- **THEN** the delete writes a `delete` audit entry, shot 3 has no number and shot 4 becomes number 3, Undo deletes shot 12, a second delete of shot 12 and a restore of a shot that is not deleted are refused, and after the restore shot 11 is number 11 again

#### Scenario: Changes of a discarded session
- **WHEN** a session is discarded, its undo window is open, and a client deletes, excludes or corrects a shot (`crates/oosst-station/src/session_actor/tests_runtime.rs`, `web/e2e/live.spec.ts`)
- **THEN** the station refuses the change with 409 and changes nothing, the Live view shows no control that changes a shot, and after the undo of the discard the totals agree with the shots

#### Scenario: Undo renumbers the next shot
- **WHEN** a session has practice shots 1, 2 and 3, the user presses Undo, and the shooter fires one more shot
- **THEN** every view shows the new shot as number 3, and no view shows the number 4

#### Scenario: Delete renumbers the later shots
- **WHEN** the user deletes shot 2 of shots 1 to 4
- **THEN** the shot table, the last-shot card and the History table show the remaining shots as 1, 2 and 3, and the deleted row shows no number

#### Scenario: Restore puts the number back
- **WHEN** the user restores the deleted shot
- **THEN** every view shows the original numbers 1 to 4 again

#### Scenario: Button names use the shown number
- **WHEN** a screen reader reads the Replay, Delete or Restore button of a shot row
- **THEN** the button name contains the number that the row shows, and the button name of a deleted row identifies the shot without a display number

#### Scenario: Undo after an exclusion
- **WHEN** a session has shots 1 and 2, the user excludes shot 2 and presses Undo
- **THEN** shot 1 is deleted, shot 2 is still excluded, and a second Undo is refused

### Requirement: FR-SES-007 Series assignment and series totals
The engine SHALL give each shot a `series_index`: one series per window in windowed phases, else `floor((n−1)/series_size) + 1` over the valid shots of the phase. Each series SHALL have one row with its totals. A series SHALL be complete when it has at least the shots of its window, or the `series_size` shots of a phase without windows; else the statistics SHALL show it as partial.

Priority: M (Must) · Milestone: M1 · Ref: 12 §4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a 10 m air pistol qualification gets 60 match shots after the sighting phase
- **THEN** shot 11 has `series_index` 2 and `number_in_series` 1, there are 6 series rows of 10 shots, and the match phase ends by shot count

#### Scenario: Series follow the session actor
- **WHEN** the user deletes a shot in the first series of 10 shots
- **THEN** the series strip, the series total, the Composite series filter and the session statistics use the core series_index, so the first series contains the next valid shot

#### Scenario: Older sessions without series data
- **WHEN** the session statistics get shots without series_index
- **THEN** the statistics group the shots by the configured series size, as before

#### Scenario: Complete series of five shots
- **WHEN** a 25 m session with `series_size` 5 has 12 shots
- **THEN** the statistics show two complete series and one partial series, and the partial series is not the worst series

#### Scenario: Stored session without the series size
- **WHEN** the user opens a session that was stored before its shots had the series size
- **THEN** the station reads the size from the stored preset of the session, and a session without a preset uses the default size of 10 shots

#### Scenario: Window of one shot and extra shots
- **WHEN** a window has 1 shot, or a window of 5 shots gets a sixth shot with the policy `flag`
- **THEN** the statistics show the series as complete, although the preset phase has another `series_size`

#### Scenario: Calibration shots before the first series
- **WHEN** a session has 5 zeroing shots and then 1 practice shot
- **THEN** the series strip shows the practice shot and its total, and the PDF series table has no calibration shot

#### Scenario: Series of more than one phase
- **WHEN** a session has match series in two phases
- **THEN** the titles are "Phase 3, Match series 1" and "Phase 4, Match series 1", and a session with one match phase has the title "Series 1"

#### Scenario: Phase number after a target change
- **WHEN** a session has match series in two phases with a target change between them (`web/src/shotNumbering.test.ts`)
- **THEN** the titles, the statistics and the exports give the phases the numbers 1 and 2, because the target change is not a phase

#### Scenario: Session without a summary
- **WHEN** a crash ends a session with series of 5 shots after 12 shots (`crates/oosst-station/src/history/tests.rs`)
- **THEN** History shows the series totals of 5, 5 and 2 shots, and not one series of 10 shots

### Requirement: FR-SES-009 Crash recovery (RECOVERED status, no shot loss)
After a crash, the station SHALL give the interrupted session the status `recovered` at the next start and SHALL keep every shot that it published before the crash.

Priority: M (Must) · Milestone: M4 · Ref: 14 §10 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station process is killed with SIGKILL during a simulator session, in three rounds, and the station starts again
- **THEN** each interrupted session has the status `recovered`, each shot published with `shot.created` is stored with the same score, the stored trace ends at most 1 s before the last published sample, and `PRAGMA integrity_check` gives `ok`

### Requirement: FR-SES-010 Session timer showing active time
The Live view SHALL show the session time as the active time from the core (`elapsed_us`), which does not include pauses.

Priority: M (Must) · Milestone: M5 · Ref: 12 §2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user pauses a running session for 1.5 s and then resumes it (E2E-05)
- **THEN** `elapsed_us` and the shown session clock do not change during the pause, and `elapsed_us` increases again after Resume

#### Scenario: Active time in the summary
- **WHEN** a session was active for 4510 s and paused for 3600 s
- **THEN** the session summary has the active time 4510 s and the paused time 3600 s

### Requirement: FR-SES-008 Session title, notes, tags and conditions
A session SHALL have a title, notes, tags and conditions. The user SHALL enter them in the New session dialog, and SHALL change them during the session and after its end. The station SHALL refuse a value outside the limits of docs/16 §4.3, for example an empty tag or a tag of more than 40 characters.

Priority: M (Must) · Milestone: M7 · Ref: 16 §4.3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Metadata at session start
- **WHEN** the user enters a title, notes, tags and conditions in the New session dialog and starts the session
- **THEN** the session row stores them in `title`, `notes`, `tags_json` and `conditions_json`

#### Scenario: Change during a session
- **WHEN** a client runs `session.update` with new notes and tags during a session
- **THEN** the session actor changes the snapshot, the station stores the values, and every client gets the new `state`

#### Scenario: Change a stored session
- **WHEN** a client sends `PATCH /api/v1/sessions/{id}` with a title and conditions for an ended session
- **THEN** the station stores the values, and History shows them and finds the session by a tag

#### Scenario: Validation
- **WHEN** a client sends a tag that is empty or longer than 40 characters, or notes longer than 2000 characters
- **THEN** the station refuses the change with 400 `invalid_args` and `details.field`

#### Scenario: Next session starts with empty metadata
- **WHEN** the user made a session with notes, tags and conditions, and opens the New session dialog again (`web/e2e/sessionMeta.spec.ts`)
- **THEN** the notes, the tags and the conditions are empty

### Requirement: FR-SES-011 Change a shot's kind after the fact (audit)
The user SHALL change the kind of a shot during a session and in a saved session. The station SHALL then renumber the shots and update the totals in one transaction, and SHALL write an audit entry.

Priority: S (Should) · Milestone: M7 · Ref: 12 §4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Sighter to match during a session
- **WHEN** the user changes a sighter to a match shot in the shot detail drawer
- **THEN** the station runs `shot.set_kind`, the engine renumbers the shots and changes the totals, and the audit log has a `change_kind` entry

#### Scenario: Kind change in a stored session
- **WHEN** the user changes the kind of a shot of an ended session in History
- **THEN** the station changes the stored shot, the numbers and the summary in one transaction, with an audit entry

### Requirement: FR-SES-012 The New session dialog remembers the last session
The New session dialog SHALL start with the session name, the target, the preset, the shooter and the discipline of the last session that this browser created. A choice that does not exist any more SHALL have its usual start value. The notes, the tags and the conditions SHALL be empty.

Priority: S (Should) · Milestone: M8 · Ref: 13 §4

#### Scenario: Reload of the page
- **WHEN** the user creates a session with a shooter, the discipline 10 m air rifle, a drill preset and a session name, another client creates a session with another target, and the user loads the page again (`web/e2e/live.spec.ts`)
- **THEN** the dialog has the five choices of the user, the input source Camera and empty notes

#### Scenario: Archived shooter
- **WHEN** a client archives the shooter of the last session (`web/e2e/live.spec.ts`)
- **THEN** the dialog has no shooter selected and keeps the other choices

#### Scenario: New default preset
- **WHEN** the setting "Default session preset" changes after the last session (`web/src/sessionMemory.test.ts`)
- **THEN** the dialog starts with the new default preset

### Requirement: FR-SES-013 Correct the details of a session
The History SHALL let the owner and a coach change the title, the shooter, the notes, the tags and the conditions of an ended session. The change SHALL NOT change a shot, a trace or a score. The hub SHALL let the user change the name of a shooter, and its next session with this shooter SHALL show the new name on each lane.

Priority: S (Should) · Milestone: - · Ref: 13 §6, 17 §4.4 · Origin: change `session-details`, 2026-12-29

#### Scenario: Correction in the History
- **WHEN** the user opens an ended session in the History, clicks "Edit details", changes the session name, selects another shooter and saves (`web/e2e/sessionMeta.spec.ts`)
- **THEN** the header, the session details and the session list show the new values, and the notes and tags stay

#### Scenario: Shooter of a stored session
- **WHEN** a client sends `PATCH /api/v1/sessions/{id}` with `shooter_id` during the session, after its end, and after the start of the next session (`crates/oosst-station/tests/session_metadata.rs`)
- **THEN** the session list finds the session with the new shooter only, and `null` removes the shooter

#### Scenario: Refused shooter
- **WHEN** the body has an unknown `shooter_id` together with a new title
- **THEN** the station answers 400 `invalid_args` and changes neither the shooter nor the title

#### Scenario: Name corrected on the hub
- **WHEN** a lane has the shooter "Ana K." and the hub opens a session with the same shooter id and the name "Ana" (`crates/oosst-station/tests/session_setup.rs`)
- **THEN** the session has the name "Ana", and the stored shooter of the lane stays "Ana K."

### Requirement: FR-SES-014 One session for each use of the New session dialog
While the station makes a new session, the New session dialog SHALL NOT send a second request. After a refused request, the dialog SHALL keep the values of the user and SHALL let the user try again.

Priority: M (Must) · Milestone: - · Ref: 13 §4

#### Scenario: Double click
- **WHEN** the user clicks "Create session" two times before the station answers (`web/src/NewSessionDialog.test.tsx`)
- **THEN** the station gets one request, and the UI shows no error

#### Scenario: Refused session
- **WHEN** the station refuses the session (`web/src/NewSessionDialog.test.tsx`)
- **THEN** the dialog shows the reason, keeps the session name, and the button works again
