## MODIFIED Requirements

### Requirement: FR-HIST-002 Progress charts
The Progress sub-tab of History SHALL show, at full width, the score average or the mean of any metric versus the date, one point per session, ISO week or month, for the sessions of the History filters. The points SHALL be in time order on a date axis, with a legend that shows a value.

Priority: S (Should) · Milestone: M8 · Ref: 11 §6 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Grouping by week
- **WHEN** sessions on Monday 2026-11-02 (average 9.8), Wednesday 2026-11-04 (average 10.2) and Monday 2026-11-09 (average 10.0) are grouped by week
- **THEN** the chart has two points: the week of 2026-11-02 with 10.0 and the week of 2026-11-09 with 10.0

#### Scenario: Metric trend
- **WHEN** the user selects the metric `aiming_time_s` and the grouping "Session"
- **THEN** the chart shows the mean aiming time of each session versus its date

#### Scenario: Sub-tabs
- **WHEN** the user opens History, selects the Progress sub-tab and reloads the page (`web/e2e/historyProgress.spec.ts`)
- **THEN** History opens on Sessions at first, the sidebar shows only the filters and the session list on both sub-tabs, the Progress sub-tab is selected after the reload (`oosst.v1.view.history.tab` is `progress`), and a filter change changes the progress points

#### Scenario: Date axis
- **WHEN** the chart shows sessions from 2026-11-02 to 2026-11-30 (`web/src/AnalysisCharts.test.tsx`)
- **THEN** the x axis labels are dates such as "2026-11-02", and no label is a day number such as "20,770"

#### Scenario: Time order
- **WHEN** two sessions on 2026-11-04 start at 09:00 and 18:00, one session is on 2026-11-03, the station lists them newest first, and the grouping is "Session" (`crates/oosst-core/src/progress.rs`, `web/src/progressData.test.ts`)
- **THEN** the points are 2026-11-03, 2026-11-04 09:00 and 2026-11-04 18:00, each x value is larger than the x value before it, and the line never goes back

#### Scenario: Legend
- **WHEN** the chart has points and no point is under the pointer, then the pointer is on the point of 2026-11-04 with the average 10.2
- **THEN** the legend shows the value name and the value of the newest point, then "2026-11-04" and 10.2; it never shows "--" while the chart has points

#### Scenario: Progress data does not load
- **WHEN** the station answers the progress request with an error
- **THEN** the Progress sub-tab shows the error and not an empty chart

#### Scenario: Refresh of the progress
- **WHEN** the user refreshes History on the Progress tab (`web/src/historyLoads.test.tsx`)
- **THEN** the browser reads the progress data again
