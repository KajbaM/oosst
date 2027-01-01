# Replay Specification

## Purpose
Replay and analysis in History: session selection, shot replay, timeline lanes, shot and episode overlays, charts, exports, session delete and the shot table columns. Narrative: `docs/design/13-ui-ux-specification.md` §6.

## Requirements

### Requirement: FR-REP-001 Session selection
Replay SHALL show the running session by default. A Browse switch SHALL let the user open any saved session while the running session continues. With no running session, History SHALL open the most recent saved session. The session list SHALL filter by discipline, mode and date range.

Priority: M (Must) · Milestone: M5 · Ref: 13 §6 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** no session is running and the user opens History
- **THEN** History opens the most recent saved session, and the user can open any saved session from the list

#### Scenario: Locked to the running session
- **WHEN** a session is running and the user opens Replay
- **THEN** Replay shows the running session, and a Browse switch lets the user pick another session without stopping the running one

#### Scenario: Scope filters
- **WHEN** the user filters by discipline, mode and date range
- **THEN** the session list shows only the matching sessions

#### Scenario: A read of an open session fails
- **WHEN** History shows a running session and one read of it fails (`web/e2e/episodeReplay.spec.ts`)
- **THEN** History shows the error, reads the session again after 1 s, and then shows the new state without the error

#### Scenario: Link to a shot of an earlier session
- **WHEN** the user opens a shot from the Live view, a newer session ends, and the user opens History again (`web/e2e/live.spec.ts`)
- **THEN** History opens the newer session, and a session of the list opens with its last shot

#### Scenario: Last shot is deleted
- **WHEN** the user opens a session, and the last record of this session is a deleted shot (`web/src/historySession.test.tsx`)
- **THEN** History shows the last shot that is not deleted, and it shows the shot group when all shots are deleted

#### Scenario: Reads of a stored session
- **WHEN** the user opens History with a stored session (`web/src/historyLoads.test.tsx`)
- **THEN** the browser reads the session list, the session and the shot metrics one time each

#### Scenario: Refresh of the open session
- **WHEN** the user refreshes History, and the station answers later (`web/src/historyLoads.test.tsx`)
- **THEN** the session stays on the page until the answer

#### Scenario: One part of a session does not load
- **WHEN** the read of one shot or of the episode list fails (`web/src/historyLoads.test.tsx`)
- **THEN** History shows the error, does not say that the session has no episodes, and removes the error of the shot after another shot loads

#### Scenario: Start of a session that waits
- **WHEN** History shows a session with the state "created", the session starts on another device, and the library has the start 1 s later (`web/src/historyLoads.test.tsx`)
- **THEN** History shows the running session with its shots

#### Scenario: Refresh of all parts
- **WHEN** the user refreshes History with all traces shown (`web/src/historyLoads.test.tsx`)
- **THEN** the browser reads the session, the metrics, the selected shot, the traces and the episodes again; a recalibration and a new shot delay do the same

#### Scenario: Import from the Progress tab
- **WHEN** the user imports a session file while the Progress tab is open (`web/src/historyLoads.test.tsx`)
- **THEN** History opens the Sessions tab with the imported session

### Requirement: FR-REP-002 Shot replay
The shot replay SHALL show the ghost trace and the progressive trace up to the playhead, in the colour modes of the trace. Its transport SHALL step ±1 sample and ±100 ms, jump to the shot, play at 0.1× to 4×, and loop a window around the shot.

In History, Previous shot and Next shot SHALL scroll only the scroll area of the shot table to show the selected row. They SHALL NOT scroll the page.

Priority: M (Must) · Milestone: M5 · Ref: 13 §6.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user replays a shot, selects 0.1×, jumps to the shot and steps one sample forward
- **THEN** the playhead is at the shot time plus one sample interval, the progressive trace ends at the playhead over the ghost, and the loop window (default −3 s … +1.5 s) repeats when loop is on

#### Scenario: Next shot without the list
- **WHEN** the user replays shot 3 of a saved session in History and presses Next shot or the next-shot key
- **THEN** the replay loads the next valid shot, and the list selects its row and scrolls its own area to show the row

#### Scenario: Navigation keeps the page in place
- **WHEN** the replay is in view, the shot table is below it, and the user presses Next shot or Previous shot
- **THEN** the page scroll position does not change

#### Scenario: Row out of the list area
- **WHEN** the next shot's row is below the visible part of the shot table scroll area
- **THEN** the list area scrolls until the row is fully visible in it, and the header row stays visible

#### Scenario: Start of a replay under the pointer
- **WHEN** the user starts a replay or a step in History at a page width of 390 to 1440 px, and the time from the shot appears in the transport (`web/e2e/history.spec.ts`)
- **THEN** no button, list or slider next to it moves, and the zoom buttons are on one row

#### Scenario: Previous shot at the start
- **WHEN** the first valid shot is selected
- **THEN** Previous shot is disabled and the key does nothing

#### Scenario: Deleted shots are skipped
- **WHEN** the next shot in time is deleted
- **THEN** Next shot goes to the next valid shot

#### Scenario: Same shot selected again
- **WHEN** the replay stands before the shot time, so the shot is not visible, and the user clicks the same time of a timeline graph again, or Replay shot of the same shot (`web/e2e/timelineLanes.spec.ts`)
- **THEN** the click on the graph moves the playhead to its time again, and Replay shot shows the complete trace with the shot

#### Scenario: A shot without its own samples
- **WHEN** the user opens a promoted shot of an old session, and the stored samples of its episode end more than 1 s before the shot (`crates/oosst-station/src/history/tests.rs`)
- **THEN** the replay shows no trace and the text "No recorded trace is available for this shot.", and it does not show the trace of another shot

#### Scenario: Next shot two times
- **WHEN** a replay plays, and the user presses Next shot again before the trace of the next shot is loaded (`web/src/TargetView.test.tsx`)
- **THEN** the replay plays the shot that is selected last

### Requirement: FR-REP-008 Delete a saved session from History
The system SHALL let the user delete a saved session from History. The system SHALL ask for confirmation, hide the session at once, offer undo for 10 s, and then delete the session with its shots, streams and audit entries. The system SHALL refuse to delete the running or paused session.

Priority: S (Should) · Milestone: M5 · Ref: 16 §4.3, §4.6 · Origin: OpenSpec change history-shot-navigation

#### Scenario: Delete with undo
- **WHEN** the user deletes a saved session and confirms
- **THEN** the session leaves the History list, a toast offers undo for 10 s, and after 10 s the library has no rows of that session

#### Scenario: Another session starts while the dialog is open
- **WHEN** the delete confirmation of a session is open, and another device starts a session, so History moves to the running session (FR-REP-001)
- **THEN** the confirmation closes, and no session is deleted

#### Scenario: Undo restores the session
- **WHEN** the user presses Undo within 10 s
- **THEN** the session is back in the list with all shots and traces

#### Scenario: Undo fails one time
- **WHEN** the user presses Undo and the request fails, for example because of a short network failure (`web/src/historyLoads.test.tsx`)
- **THEN** the page shows the reason, and the toast offers undo again until the 10 s end

#### Scenario: Cancel keeps the session
- **WHEN** the user cancels the confirmation
- **THEN** nothing changes

#### Scenario: Another session opens during a slow delete
- **WHEN** the user confirms the delete of session A, presses Cancel before the answer of the station, and opens session B (`web/src/historyLoads.test.tsx`)
- **THEN** session B stays open after the answer, session A leaves the list, and the toast offers undo for it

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

### Requirement: FR-REP-003 Synchronised timeline lanes
The History shot view SHALL show the lanes distance from the centre, X/Y, speed and audio envelope on one time axis relative to the shot. A zoom or a pan on one lane SHALL change every lane. The replay playhead SHALL be a line on every lane. A drag on a lane SHALL select a brush window (FR-MET-010).

Priority: M (Must) · Milestone: M8 · Ref: 13 §6.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Synchronised zoom and reset
- **WHEN** the user zooms in on the speed lane, or pans it
- **THEN** the distance, X/Y and audio lanes show the same time range
- **AND WHEN** the user selects "Reset lane zoom"
- **THEN** every lane shows the full recorded window

#### Scenario: Zoom buttons keep the shot in view
- **WHEN** the shot is in the visible time range, and the user selects "Zoom lanes in" 10 times (`web/src/TimelineLanes.test.tsx`)
- **THEN** the line of the shot stays at its place in each lane, and the lanes show the hold directly before the shot

#### Scenario: Playhead on the lanes
- **WHEN** the shot replay plays or the user steps it
- **THEN** each lane shows a line at the playhead time

#### Scenario: Distance lane references
- **WHEN** the distance lane shows a shot on the 10 m Air Rifle target
- **THEN** it has the ring reference lines of the live distance graph (the largest distance that still scores 10 and 9, from the core) with their score labels, and a marker at the shot time

#### Scenario: Labels and height of a lane
- **WHEN** two reference lines of a lane are less than one text height apart (`web/src/TimelineLanes.test.tsx`, `web/e2e/timelineLanes.spec.ts`)
- **THEN** their labels are side by side, each label starts at its line, and a lane with one curve has no empty area below its time axis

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

### Requirement: FR-REP-004 Overlay comparison of up to 10 shot traces aligned at the shot time
History SHALL overlay the traces of up to 10 shots that the user selects, each in the window from −C to +`metrics.followthrough_ms` around its shot time, either moved so its shot point is at the target centre or in absolute coordinates. Each trace SHALL have its own colour, and a legend SHALL name the shots.

Priority: S (Should) · Milestone: M8 · Ref: 13 §6.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Compare three shots at the shot point
- **WHEN** the user ticks shots 1, 2 and 4 in the History shot table and selects Compare with "At shot point"
- **THEN** the target shows three traces in three colours, each shot point is at the target centre, and the legend lists shots 1, 2 and 4

#### Scenario: Absolute coordinates
- **WHEN** the user selects "Absolute"
- **THEN** each trace keeps its recorded coordinates, and its shot point is at the shot position

#### Scenario: At most 10 shots
- **WHEN** 10 shots are ticked
- **THEN** the other tick boxes are disabled, and the list says that the limit is 10 shots

#### Scenario: Traces route
- **WHEN** a client calls `GET /api/v1/history/sessions/{id}/traces?shots=1,2&before_ms=1000&after_ms=500`
- **THEN** the response has one entry per shot with `number`, `t_us`, `x_mm`, `y_mm` and the `points` in [t_us − 1000 ms, t_us + 500 ms]
- **AND WHEN** a shot number does not exist, or more than 200 shots are requested
- **THEN** the route answers 404 for the unknown shot and 400 for too many shots

### Requirement: FR-REP-005 Non-shot episode list and replay
History SHALL list the stored non-shot episodes of a session with their start time, duration and last-C hold metrics, and SHALL replay a selected episode on the target with the shot replay transport, without a shot.

Priority: S (Should) · Milestone: M8 · Ref: 13 §6.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Episode list
- **WHEN** a saved session has two stored non-shot episodes and one shot episode
- **THEN** the History Episodes panel lists the two non-shot episodes with the numbers 1 and 2, their start time, their duration and their hold radius, hold ratio and sway frequency

#### Scenario: No episodes
- **WHEN** a session has no stored non-shot episode
- **THEN** the panel says that the session has no non-shot episodes

#### Scenario: Episode of a running session
- **WHEN** History shows a session that runs, and a non-shot episode or the session ends (`web/src/historyLoads.test.tsx`)
- **THEN** the panel lists the new episode without a reload of the page, 5 s after the end of the episode at the latest

#### Scenario: Replay an episode
- **WHEN** the user selects "Replay episode 2"
- **THEN** the target shows the trace of the second episode of the list without a shot marker, and Play, step and seek work as for a shot

#### Scenario: Heading of an episode
- **WHEN** the target shows a non-shot episode (`web/src/historySession.test.tsx`)
- **THEN** the heading of the replay is "Non-shot episode replay", and the button "Shot group" is not pressed

#### Scenario: Back to a shot
- **WHEN** the user then selects a shot in the shot table, "Shot group", or the previous or next shot
- **THEN** the target shows that shot or the group, and no episode is selected

#### Scenario: Episode route
- **WHEN** a client calls `GET /api/v1/history/sessions/{id}/episodes/{number}` for a stored non-shot episode
- **THEN** the response has `episode` (the row), `points` (its samples) and `metrics` (FR-MET-008)
- **AND WHEN** the episode does not exist or has no stored samples
- **THEN** the route answers 404

#### Scenario: Episode after a target swap
- **WHEN** a session has a precision face and then a rapid-fire face with one non-shot episode on each (`crates/oosst-station/src/history/tests_faces.rs`), and the user replays an episode of the second face (`web/e2e/episodeReplay.spec.ts`)
- **THEN** `episode.target_id` names the face of the episode, also for a session that an older station stored without `faces`, and the replay draws this face

### Requirement: FR-REP-006 Group and statistics tabs, with charts and correlation scatter
History SHALL show, for the shots of the statistics scope, a histogram of the score or of any metric, a correlation scatter of any two metrics with the core regression line, r, p-value and n, the mean score per aiming-time bucket, and the time between shots against the score.

Priority: M (Must) · Milestone: M8 · Ref: 13 §6.3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Correlation scatter
- **WHEN** the user opens the Charts panel of a session with 10 valid shots that have metrics
- **THEN** the scatter shows aiming time against score with a regression line, and the caption shows r, p and n = 10 from the core; a p-value below 0.001 shows as `p < 0.001`

#### Scenario: Browser with a decimal comma
- **WHEN** the browser has German texts, and the user opens the Charts panel (`web/e2e/analysisCharts.spec.ts`)
- **THEN** the axes and the legend have a decimal point and no separator of the thousands, as all other numbers of the page

#### Scenario: Ticks of 0.25 s
- **WHEN** the time axis of a graph has a tick at each 0.25 s (`web/src/chartNumbers.test.ts`)
- **THEN** the labels are `-0.50`, `-0.25`, `0.00` and `0.25`: each label shows its value without a round-off

#### Scenario: Names and units of the axes
- **WHEN** the Charts panel or the Scope graphs panel shows a chart (`web/src/AnalysisCharts.test.tsx`, `web/e2e/analysisCharts.spec.ts`)
- **THEN** each axis has the name of its value with the unit, for example `Aiming time (s)`, the legend uses the same name, and all ticks of an axis have the same number of decimals

#### Scenario: Too few shots for a correlation
- **WHEN** the scope has fewer valid shots than `analysis.min_n_correlation`
- **THEN** the scatter shows the points without a regression line, and the caption says that at least that number of shots is needed

#### Scenario: Equal values have no correlation
- **WHEN** the scope has 60 shots that all have the score 0 (`web/src/chartNumbers.test.ts`, `web/src/report/reportData.test.ts`)
- **THEN** the caption of the chart and of the report says that all values of one axis are equal, and it does not ask for more shots

#### Scenario: Histogram
- **WHEN** the user selects the histogram of `s1_mm_s`
- **THEN** the chart shows the count of shots per bin from the core, and the bin counts add up to the number of shots with an `s1_mm_s` value

#### Scenario: Score by aiming time
- **WHEN** the aiming times are 3, 3.5, 5 and 9 s with the scores 10.0, 9.0, 10.5 and 8.0 and the bucket is 2 s
- **THEN** the buckets 2–4 s, 4–6 s and 8–10 s have the mean scores 9.5, 10.5 and 8.0

#### Scenario: Bars of a chart
- **WHEN** a chart with bars shows two mean scores of 9.90 and 9.91, or the counts of a histogram (`web/src/chartNumbers.test.ts`)
- **THEN** each bar is completely in the chart, counts and shares start at 0, and scores start at a full ring at least 0.5 below the lowest bar, so that almost equal scores have almost equal bars

#### Scenario: Interval against score
- **WHEN** the user selects the chart "Time between shots"
- **THEN** the scatter shows `interval_s` on the x axis and the score on the y axis, and the first shot of the session has no point

#### Scenario: Histogram bins from the core
- **WHEN** the values are 1, 2, 2, 3, 9 with 4 bins
- **THEN** the bins are [1, 3), [3, 5), [5, 7), [7, 9] with the counts 3, 1, 0, 1

#### Scenario: Bucket means from the core
- **WHEN** the pairs (3, 100), (3.5, 90), (5, 105), (9, 80) are put in 2 s buckets
- **THEN** the buckets are [2, 4) with n = 2 and mean 95, [4, 6) with n = 1 and mean 105, and [8, 10) with n = 1 and mean 80

### Requirement: FR-REP-007 Exports from Replay (CSV, PNG/SVG, PDF, .oosst)
The History (replay) view SHALL offer every session export of FR-DATA-004 from its Export menu.

Priority: M (Must) · Milestone: M8 · Ref: 13 §6.3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Export menu in the History session view
- **WHEN** the user opens a saved session in History
- **THEN** the session header has an Export menu with Shots (CSV), Trace (CSV), Summary (JSON), Target (PNG) and Target (SVG), and each entry downloads the file of FR-DATA-004

#### Scenario: Trace export follows the selection
- **WHEN** a shot is selected and the user exports the trace CSV
- **THEN** the file has the trace of that shot only; with no shot selected, it has the traces of all valid shots

#### Scenario: Session file from Replay
- **WHEN** the user selects "Session file (.oosst)" in the Export menu of History
- **THEN** the station gives the session file of FR-DATA-004

#### Scenario: PDF from Replay
- **WHEN** the user exports the PDF report from History
- **THEN** the dialog of FR-PAR-015 asks for the sections and downloads the PDF

### Requirement: FR-REP-010 Share image of a session
History SHALL make an image with the highlights of a saved session. The core SHALL find the facts and select the strongest ones. The user SHALL select the scores (decimal, integer or both), the headline, the facts and the picture. The image SHALL show the name OOSST and mark a simulator session. The shooter name SHALL be off until the user switches it on. OOSST SHALL NOT send the image to another computer.

Priority: S (Should) · Milestone: M8 · Ref: 11 §6.1, 13 §6.5

#### Scenario: Image of a session
- **WHEN** the user opens a saved session with shots and clicks "Share image"
- **THEN** a preview shows the image with a headline and the trace of the best shot, and "Save image" downloads a PNG file of 1080 × 1350 px

#### Scenario: Story format and all shots
- **WHEN** the user selects the story format and the picture "All shots"
- **THEN** the image has 1080 × 1920 px and shows all shots without a trace

#### Scenario: Highlights of different sessions
- **WHEN** one session has the best average of the shooter, and another session has three shots of low score
- **THEN** the first image has the headline "new personal best average", and the second one shows its best shot and its number of shots, without an average

#### Scenario: One ten
- **WHEN** a session has one shot, and this shot is an inner ten (`web/src/share/highlights.test.ts`)
- **THEN** the facts are "1 ten", "1 inner ten" and "1 shot"

#### Scenario: Decimal, integer or both scores
- **WHEN** a session has the total 412.8 (396 points), and the user selects the headline "total" and then the scores "Decimal", "Integer" and "Decimal and integer"
- **THEN** the headline is "412.8", "396" and "412.8 / 396"

#### Scenario: Integer scores in the image
- **WHEN** a session has the best decimal average but not the best integer average of the shooter, and the user selects "Integer"
- **THEN** the image has no "new personal best average", and it has no "perfect shot" for a 10.9

#### Scenario: Selected facts
- **WHEN** the user opens the dialog for a session of 40 shots, switches "total" on and switches "average" off
- **THEN** the image first has "40 shots" in the automatic selection, then shows the total and not the average, and the dialog has the same choices for the next image

#### Scenario: Private at first
- **WHEN** the session has a shooter and the user opens the dialog
- **THEN** the image does not show the shooter name until the user switches "Show the shooter name" on

#### Scenario: Session without a shot
- **WHEN** the session has no shot that counts in its statistics
- **THEN** History does not show the button "Share image"

#### Scenario: Shot far above the centre
- **WHEN** the shot with the largest distance is at 12 o'clock, and the image shows all shots with two rows of facts
- **THEN** the picture of the target shows that shot completely

#### Scenario: Series of five shots
- **WHEN** a 25 m session has two or more complete series of 5 shots
- **THEN** the facts have "best series"

#### Scenario: Shot that counts zero
- **WHEN** a 10.6 out of its window counts 0
- **THEN** the numbers of tens and inner tens do not contain it, as in the statistics

### Requirement: FR-REP-011 Comparison with international results in the share image
The share image SHALL be able to show one comparison of the session with a world record or a competition of the same discipline. The core SHALL calculate the place or the percent, and it SHALL select the strongest comparison on request. A session with another number of shots SHALL be compared by its average, and the image SHALL say so. The comparison SHALL be off at first. The results SHALL have a public source and no athlete names.

Priority: C (Could) · Milestone: M8 · Ref: 11 §6.2, 13 §6.5

#### Scenario: Complete qualification
- **WHEN** a session of 60 shots of 10 m air pistol has 575 points, and the user selects "Paris 2024 Olympics, men's qualification"
- **THEN** the image shows "Place 14 of 34" "Total 575", and a scale with the labels "554", "average 572.6" and "584"

#### Scenario: Short training
- **WHEN** a session of 30 shots has 289 points, and the user selects the same competition
- **THEN** the image shows "Place 7 of 34" and "578 at this average over 60 shots"

#### Scenario: Record
- **WHEN** a session of 60 shots of 10 m air rifle has the total 600.0, and the user selects "World record, men (2023)"
- **THEN** the image shows "94.0 %" and "of the world record, men"

#### Scenario: Off at first
- **WHEN** the user opens the dialog for the first time
- **THEN** the image has no comparison, and after a selection the dialog has the same choice for the next image

#### Scenario: No comparison
- **WHEN** the session has fewer than 10 shots, or no result has its discipline
- **THEN** the choice "Comparison" is not available and says what it needs

#### Scenario: Strongest comparison
- **WHEN** the user selects "Automatic: the strongest comparison", and the session has a score equal to or higher than 1 of 2 athletes of one competition and 2 of 3 athletes of another one
- **THEN** the image shows the place in the competition with 3 athletes

#### Scenario: Behind all athletes
- **WHEN** the user selects "Automatic: the strongest comparison", and each athlete of each competition has a higher score than the session
- **THEN** the image shows the record with the highest percent

### Requirement: FR-REP-012 Import of comparison results
The user SHALL be able to import a file with results for the comparison of FR-REP-011, and to remove it. The core SHALL check the file. An imported result SHALL replace a built-in result with the same id. The station SHALL keep the file in its library. OOSST SHALL NOT download results.

Priority: C (Could) · Milestone: M8 · Ref: 11 §6.2, 13 §6.5, 17 §4.3

#### Scenario: Own results
- **WHEN** a coach or the owner imports a file with the result "club championship" for 10 m air pistol
- **THEN** the choice "Comparison" of an air pistol session has "Club championship", also after a restart of the station

#### Scenario: File with an error
- **WHEN** the user imports a file with another schema, an unknown field, or scores that are not sorted
- **THEN** the station answers 400 `invalid_args`, the dialog shows the reason, and the stored file does not change

#### Scenario: Remove
- **WHEN** the user clicks "Remove imported results"
- **THEN** the choice "Comparison" has only the built-in results

#### Scenario: Viewer
- **WHEN** a client with the role `viewer` opens the dialog
- **THEN** it can select a comparison, and it has no import button

### Requirement: FR-REP-013 Names in the session list
The session list of History SHALL show the name of the target of each session, from the copy of the target that the session stores. The search SHALL find this name. When the copy cannot be read, the list SHALL show the id of the target. Each page SHALL take the texts for the status and the input source of a session from the text catalogue.

Priority: S (Should) · Milestone: M8 · Ref: 17 §4

#### Scenario: Custom target
- **WHEN** a session used the custom target "Club 25 m", and the user deleted this target later
- **THEN** the list shows "Club 25 m" for the session, and the search "club" finds it

#### Scenario: Damaged copy
- **WHEN** the stored copy of the target of one session is damaged
- **THEN** the list shows the id of the target for this session, and all other sessions do not change
