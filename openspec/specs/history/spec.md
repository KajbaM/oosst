# History Specification

## Purpose

Requirements for the History view across sessions: the per-shooter session list with filters, progress charts, personal bests and the training volume (docs/11 §6, docs/13 §6).

## Requirements

### Requirement: FR-HIST-001 Per-shooter session list with filters (discipline, mode, date)
The History session list SHALL filter by shooter, discipline, session mode and date range, alone or together.

Priority: M (Must) · Milestone: M8 · Ref: 13 §6 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Shooter filter
- **WHEN** the user selects the shooter "Ana" in the History scope group
- **THEN** the list shows only the sessions of Ana, and the count shows "<shown> of <total> sessions"

#### Scenario: Shooter and discipline
- **WHEN** the user selects the shooter "Ana" and the discipline "10 m Air Pistol"
- **THEN** the list shows only Ana's 10 m Air Pistol sessions

### Requirement: FR-HIST-002 Progress charts
History SHALL show the score average or the mean of any metric versus the date, one point per session, ISO week or month, for the sessions of the History filters.

Priority: S (Should) · Milestone: M8 · Ref: 11 §6 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Grouping by week
- **WHEN** sessions on Monday 2026-11-02 (average 9.8), Wednesday 2026-11-04 (average 10.2) and Monday 2026-11-09 (average 10.0) are grouped by week
- **THEN** the chart has two points: the week of 2026-11-02 with 10.0 and the week of 2026-11-09 with 10.0

#### Scenario: Metric trend
- **WHEN** the user selects the metric `aiming_time_s` and the grouping "Session"
- **THEN** the chart shows the mean aiming time of each session versus its date

### Requirement: FR-HIST-003 Personal bests per discipline and preset
History SHALL show, for each discipline and preset, the best total of a complete session, the best series and the best average per 10 shots, with the date and the session.

Priority: S (Should) · Milestone: M8 · Ref: 11 §6 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Bests
- **WHEN** two 60-shot qualifications of the preset "ISSF AP qualification" total 570.4 and 575.1, with the best series 98.6 in the first
- **THEN** the bests show the total 575.1 with its date, the series 98.6 with its date, and the best average per 10 shots 95.85

### Requirement: FR-HIST-004 Training-volume calendar (shots per day)
History SHALL show the shots per day as a calendar heat map for the last 26 weeks, and the share of dry and live shots.

Priority: S (Should) · Milestone: M8 · Ref: 11 §6 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Shots per day
- **WHEN** two sessions on 2026-11-02 have 40 and 20 shots and one session on 2026-11-04 has 30 shots
- **THEN** the calendar shows 60 shots on 2026-11-02 and 30 on 2026-11-04

#### Scenario: Dry and live share
- **WHEN** the sessions have 60 dry shots and 30 air (live) shots
- **THEN** the panel shows dry 66.7 % and live 33.3 %

#### Scenario: Progress route
- **WHEN** a client calls `GET /api/v1/history/progress`
- **THEN** the response has one entry per saved session with `date`, `shooter_id`, `discipline_id`, `preset_id`, `fire_mode`, `shots`, `total_tenths`, `average_tenths`, `series_tenths`, `mean_radius_mm` and `metrics` (the mean of each stored shot metric)

### Requirement: FR-HIST-005 Side-by-side comparison of two sessions
History SHALL compare the open session with a second saved session: the session info values of docs/11 §4 and the mean of each visible metric of both sessions, with the difference, computed by the core. The user SHALL be able to use the second session as the model of the scope graphs.

Priority: S (Should) · Milestone: M8 · Ref: 11 §6 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Values side by side
- **WHEN** session A has 10 valid shots with the total 98.5 and session B has 10 valid shots with the total 95.0, and the user selects B in the Compare panel of A
- **THEN** the panel shows the totals 98.5 and 95.0 and the difference +3.5, and the other session info values of both sessions

#### Scenario: Metric means
- **WHEN** the visible metric `aiming_time_s` has the means 6.0 s in A and 7.5 s in B
- **THEN** the panel shows 6.0, 7.5 and −1.5 for `aiming_time_s`

#### Scenario: Use as model
- **WHEN** the user selects "Use as model"
- **THEN** the scope graphs show session B as the model

#### Scenario: No second session
- **WHEN** no second session is selected
- **THEN** the panel shows only the session select
