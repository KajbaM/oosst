# History Specification

## Purpose

Requirements for the History view across sessions: the per-shooter session list with filters, progress charts, personal bests and the training volume (docs/11 §6, docs/13 §6).

## Requirements

### Requirement: FR-HIST-001 Per-shooter session list with filters (discipline, mode, date)
The History session list SHALL filter by shooter, discipline, session mode and date range, alone or together. Each filter of the History sidebar SHALL show its complete text.

Priority: M (Must) · Milestone: M8 · Ref: 13 §6 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Shooter filter
- **WHEN** the user selects the shooter "Ana" in the History scope group
- **THEN** the list shows only the sessions of Ana, and the count shows "<shown> of <total> sessions"

#### Scenario: Shooter and discipline
- **WHEN** the user selects the shooter "Ana" and the discipline "10 m Air Pistol"
- **THEN** the list shows only Ana's 10 m Air Pistol sessions

#### Scenario: Filters fit the sidebar
- **WHEN** History opens at 1280×800 and at 820×1180 (`web/e2e/controlStyle.spec.ts`)
- **THEN** each filter is in its own row at the width of the sidebar, and each select and date input shows its complete text, for example "All disciplines" and not "All discipline"

#### Scenario: Discard with an open History page
- **WHEN** a History page is open, and the ended live session is discarded and then the discard is undone, on this page or in another browser (`web/src/historyLoads.test.tsx`, `web/e2e/live.spec.ts`)
- **THEN** the session goes out of the list at the discard and is in the list again after the undo, without a reload of the page

#### Scenario: Discard of the open session
- **WHEN** a History page shows the live session, and another browser discards it (`web/src/historyLoads.test.tsx`)
- **THEN** the page closes the discarded session and opens the newest session of the list

#### Scenario: Change of another client
- **WHEN** a History page is open, and another client deletes, restores, imports or changes a stored session (`web/src/historyLoads.test.tsx`, `web/e2e/historyDelete.spec.ts`, `crates/oosst-station/tests/history_delete.rs`)
- **THEN** the station sends `history.changed` after the commit, and the page shows the new list and the new values without a refresh. A page that showed the deleted session opens the newest session

#### Scenario: Lost message about a change
- **WHEN** the live stream of an open page has a gap on the channel `state`, or the station started again, for example after the restore of a backup (`web/src/liveStation.test.ts`)
- **THEN** the page reads the list and the open session again

#### Scenario: Unreadable session
- **WHEN** the library has one good session, one ended session with damaged data and three open sessions with damaged data (no JSON, no UTF-8 text, a blob), and the station starts (`crates/oosst-station/src/history/tests_backup.rs`)
- **THEN** the library opens, the list has the good session and four sessions with the status `unreadable`, the progress view has the good session only, and the detail of a damaged session gives an error that names it

#### Scenario: Damaged column
- **WHEN** one column of one session row has a value of a wrong type or a text that is not UTF-8 (`crates/oosst-station/src/history/tests_backup.rs`)
- **THEN** the list has all the other sessions, and the damaged session is in the list too, with the status `unreadable` when the list cannot read its times or its data

### Requirement: FR-HIST-002 Progress charts
The Progress sub-tab of History SHALL show, at full width, the score average or the mean of any metric versus the date, one point per session, ISO week or month, for the sessions of the History filters. The points SHALL be in time order on a date axis, with a legend that shows a value.

Priority: S (Should) · Milestone: M8 · Ref: 11 §6 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Grouping by week
- **WHEN** sessions on Monday 2026-11-02 (average 9.8), Wednesday 2026-11-04 (average 10.2) and Monday 2026-11-09 (average 10.0) are grouped by week
- **THEN** the chart has two points: the week of 2026-11-02 with 10.0 and the week of 2026-11-09 with 10.0

#### Scenario: Metric trend
- **WHEN** the user selects the metric `aiming_time_s` and the grouping "Session"
- **THEN** the chart shows the mean aiming time of each session versus its date

#### Scenario: Average of a direction
- **WHEN** the shots of a session have `dir_deg` 350 and 20, and the user selects this metric (`crates/oosst-station/src/history/tests.rs`)
- **THEN** the value of the session is 5°, and the value of a week is the mean direction of its sessions

#### Scenario: Sub-tabs
- **WHEN** the user opens History, selects the Progress sub-tab and reloads the page (`web/e2e/historyProgress.spec.ts`)
- **THEN** History opens on Sessions at first, the sidebar shows only the filters and the session list on both sub-tabs, the Progress sub-tab is selected after the reload (`oosst.v1.view.history.tab` is `progress`), and a filter change changes the progress points

#### Scenario: Date axis
- **WHEN** the chart shows sessions from 2026-11-02 to 2026-11-30 (`web/src/AnalysisCharts.test.tsx`)
- **THEN** the x axis labels are dates such as "2026-11-02", and no label is a day number such as "20,770"

#### Scenario: Date axis at the change to summer time
- **WHEN** the ticks are the midnights from 2027-03-27 to 2027-03-30 in the time zone Europe/Ljubljana (`web/src/AnalysisCharts.test.tsx`)
- **THEN** each label is a date without a time, although the day 2027-03-28 has 23 hours

#### Scenario: Time order
- **WHEN** two sessions on 2026-11-04 start at 09:00 and 18:00, one session is on 2026-11-03, the station lists them newest first, and the grouping is "Session" (`crates/oosst-core/src/progress.rs`, `web/src/progressData.test.ts`)
- **THEN** the points are 2026-11-03, 2026-11-04 09:00 and 2026-11-04 18:00, each x value is larger than the x value before it, and the line never goes back

#### Scenario: Legend
- **WHEN** the chart has points and no point is under the pointer, then the pointer is on the point of 2026-11-04 with the average 10.2
- **THEN** the legend shows the value name and the value of the newest point, then "2026-11-04" and 10.2; it never shows "--" while the chart has points

#### Scenario: Sessions with only sighters
- **WHEN** two of three sessions in the scope have only sighters (`web/e2e/historyProgress.spec.ts`)
- **THEN** the chart has one point, a text below it says that 2 sessions have only sighters and that sighters are not a result, and the table of the bests has no row without a best

#### Scenario: Total of a session without a result
- **WHEN** the value is the total, one session has the total 100.0, one session has only sighters, and one session has no shot (`web/src/progressData.test.ts`)
- **THEN** the chart has one point with 100.0, with decimal and with integer scores, and it has no point with 0

#### Scenario: Progress data does not load
- **WHEN** the station answers the progress request with an error
- **THEN** the Progress sub-tab shows the error and not an empty chart

#### Scenario: Refresh of the progress
- **WHEN** the user refreshes History on the Progress tab (`web/src/historyLoads.test.tsx`)
- **THEN** the browser reads the progress data again

### Requirement: FR-HIST-003 Personal bests per discipline and preset
History SHALL show, for each discipline and preset, the best total of a complete session, the best series and the best average per 10 shots, with the date and the session, in a table of the Progress sub-tab that clips no text.

Priority: S (Should) · Milestone: M8 · Ref: 11 §6 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Bests
- **WHEN** two 60-shot qualifications of the preset "ISSF AP qualification" total 570.4 and 575.1, with the best series 98.6 in the first
- **THEN** the bests show the total 575.1 with its date, the series 98.6 with its date, and the best average per 10 shots 95.85

#### Scenario: Bests table is not clipped
- **WHEN** the Progress sub-tab shows the bests of three disciplines at 1280×800 and at 820×1180 (`web/e2e/historyProgress.spec.ts`)
- **THEN** each header and cell text of the bests table is complete, for example "Best total" and not "Bes", or the table scrolls inside its panel and no text is cut

#### Scenario: Sighters are not in the bests
- **WHEN** a session has 15 sighters and 10 match shots with the total 95.0
- **THEN** its average per 10 shots is 95.0, and a session with only sighters gives no best

### Requirement: FR-HIST-004 Training-volume calendar (shots per day)
History SHALL show the shots per day as a calendar heat map for the last 26 weeks, and the share of dry and live shots, at full width in the Progress sub-tab.

Priority: S (Should) · Milestone: M8 · Ref: 11 §6 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Shots per day
- **WHEN** two sessions on 2026-11-02 have 40 and 20 shots and one session on 2026-11-04 has 30 shots
- **THEN** the calendar shows 60 shots on 2026-11-02 and 30 on 2026-11-04

#### Scenario: Month names
- **WHEN** the calendar shows the days from 2026-05-22 to 2026-11-20 (`web/src/progressData.test.ts`, `web/e2e/historyProgress.spec.ts`)
- **THEN** the short names of the months June to November are above the calendar, each one above the week with the first day of the month

#### Scenario: Text of a day
- **WHEN** the pointer stays on 2026-11-02 in a browser with the locale `de-DE`
- **THEN** the text is "02.11.2026: 60 shots", with the date format of the personal bests

#### Scenario: Dry and live share
- **WHEN** the sessions have 60 dry shots and 30 air (live) shots
- **THEN** the panel shows dry 66.7 % and live 33.3 %

#### Scenario: Progress route
- **WHEN** a client calls `GET /api/v1/history/progress`
- **THEN** the response has one entry per saved session with `date`, `started_utc`, `shooter_id`, `discipline_id`, `preset_id`, `fire_mode`, `shots`, `total_tenths`, `average_tenths`, `series_tenths`, `mean_radius_mm` and `metrics` (the mean of each stored shot metric, without the follow-through values of shots with recoil, docs/11 §2.5)

#### Scenario: Progress tab layout
- **WHEN** the Progress sub-tab opens at 1280×800 (`web/e2e/historyProgress.spec.ts`)
- **THEN** the chart, the bests table and the calendar use the width of the view next to the sidebar, the 26 weeks of the calendar are in one row of week columns, and the line "Last 26 weeks · dry 2.8 % · live 97.2 %" is on one line

#### Scenario: Local day
- **WHEN** a session starts at 2026-11-02 23:30 UTC and the browser runs in the time zone Europe/Ljubljana
- **THEN** the calendar, the bests and the chart have the session on 2026-11-03, as the date filter of History does

#### Scenario: Recoil in the progress values
- **WHEN** a session has a dry shot with `followthrough_mm` 2 and a cartridge shot with 80, and `aiming_time_s` 2 and 80 (`crates/oosst-station/src/history/tests.rs`)
- **THEN** its entry has `followthrough_mm` 2 and `aiming_time_s` 41

### Requirement: FR-HIST-005 Side-by-side comparison of two sessions
History SHALL compare the open session with a second saved session: the session info values of docs/11 §4 and the mean of each visible metric of both sessions, with the difference, computed by the core. The user SHALL be able to use the second session as the model of the scope graphs.

Priority: S (Should) · Milestone: M8 · Ref: 11 §6 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Values side by side
- **WHEN** session A has 10 valid shots with the total 98.5 and session B has 10 valid shots with the total 95.0, and the user selects B in the Compare panel of A
- **THEN** the panel shows the totals 98.5 and 95.0 and the difference +3.5, and the other session info values of both sessions

#### Scenario: Session with two targets
- **WHEN** a compared session has shots on two targets (`web/src/SessionCompare.test.tsx`)
- **THEN** its totals use all result shots, and its group and aim values use only the shots on the target of its last result shot (FR-MET-004)

#### Scenario: Metric means
- **WHEN** the visible metric `aiming_time_s` has the means 6.0 s in A and 7.5 s in B
- **THEN** the panel shows 6.0, 7.5 and −1.5 for `aiming_time_s`

#### Scenario: Units and decimals
- **WHEN** the panel shows the number of shots, the total, the shooting time and a metric (`web/src/compareRows.test.ts`, `web/e2e/sessionCompare.spec.ts`)
- **THEN** a number of shots has no decimals, each other value has the decimals of the session info, and the name of a value has its unit, for example `Shooting time (s)`

#### Scenario: Difference of directions
- **WHEN** the metric `dir_deg` has the means 10° in A and 350° in B (`web/src/compareRows.test.ts`)
- **THEN** the difference is +20°, the shortest turn from B to A

#### Scenario: Use as model
- **WHEN** the user selects "Use as model"
- **THEN** the scope graphs show session B as the model

#### Scenario: No second session
- **WHEN** no second session is selected
- **THEN** the panel shows only the session select

#### Scenario: Shots that are not in the result
- **WHEN** session B also has a deleted shot, an excluded shot and a sighter (`web/e2e/sessionCompare.spec.ts`)
- **THEN** the values of B are the values of its 5 result shots, as in the session info

### Requirement: FR-HIST-006 Simulator sessions are no training
The progress chart, the personal bests and the training calendar SHALL leave out the sessions with the simulator. When the History filters show such sessions, the Progress sub-tab SHALL show their number and let the user include them. The personal-best facts of the share image SHALL compare only sessions with the same input source. The PDF report of a session with the simulator SHALL name the simulator.

Priority: S (Should) · Milestone: M8 · Ref: 11 §6, 13 §6

#### Scenario: Bests of real shots
- **WHEN** a camera session has the total 560.0, and a simulator session of the same preset has the total 654.0
- **THEN** the best total is 560.0, and the panel shows "Include 1 session with the simulator"

#### Scenario: The user includes the simulator
- **WHEN** the user selects this check box and loads the page again
- **THEN** the best total is 654.0, the calendar has the shots of both sessions, and the check box is still selected

#### Scenario: Share image
- **WHEN** the user opens the share image of the best camera session, and a simulator session has a higher average
- **THEN** the image shows the personal best of the camera session

#### Scenario: PDF report
- **WHEN** the user makes the PDF report of a simulator session with the section "General information"
- **THEN** the report has the line "Input source" with the value "simulator", and the report of a camera session does not have this line

### Requirement: FR-HIST-007 Start time in the lists of sessions
Each list of History that lets the user select another session SHALL show the title and the local start time of each session.

Priority: S (Should) · Milestone: M8 · Ref: 13 §6

#### Scenario: Two sessions with one title
- **WHEN** two saved sessions have the title "Training" and started at 10:00 and 12:30, and the user opens "Compare with" or "Model"
- **THEN** the list has two different entries, each one with the title "Training", the date and its start time
