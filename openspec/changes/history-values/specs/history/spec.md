## MODIFIED Requirements

### Requirement: FR-HIST-004 Training-volume calendar (shots per day)
History SHALL show the shots per day as a calendar heat map for the last 26 weeks, and the share of dry and live shots, at full width in the Progress sub-tab.

Priority: S (Should) · Milestone: M8 · Ref: 11 §6 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Shots per day
- **WHEN** two sessions on 2026-11-02 have 40 and 20 shots and one session on 2026-11-04 has 30 shots
- **THEN** the calendar shows 60 shots on 2026-11-02 and 30 on 2026-11-04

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
