## Why
A UI review by the project owner on 2026-12-16 found that the Progress part of the History sidebar (FR-HIST-002 to FR-HIST-004, `web/src/ProgressPanel.tsx`) is not usable:

1. The x axis of the progress chart shows day numbers ("20,770") and not dates.
2. The chart line goes back: sessions of one day have the same x value, and the line has vertical jumps between them. The core sorts the points by the day only (`oosst-core::progress::group`), and the station lists the sessions newest first.
3. The legend shows "Value: -- Mean: --" when no point is under the pointer.
4. The personal-bests table per discipline is clipped ("Bes"), and the "Last 26 weeks · dry 2.8 % · live 97.2 %" calendar is too narrow. The sidebar is about 300 px wide.

The project owner decided on 2026-12-16: History gets two sub-tabs, Sessions and Progress. Progress uses the full width. The sidebar keeps only the session list and the filters.

## What Changes
- History has the sub-tabs Sessions (one session, as today) and Progress (the progress chart, the personal bests and the training calendar, full width). The choice is a view setting of the browser (`oosst.v1.view.history.tab`, default `sessions`).
- The sidebar keeps the filters and the session list on both sub-tabs. The Progress tab uses the sessions of the filters.
- Each filter of the sidebar is in its own row at the full sidebar width, so no select or date input clips its text ("All discipline", "mm/dd/yyy" before; FR-HIST-001).
- The progress chart:
  - The x axis shows dates.
  - With the grouping "Session", each point is at the start time of its session, so the points are in time order and the line never goes back. Each entry of `GET /api/v1/history/progress` gets `started_utc`. The core sorts by the start time, then by the session id.
  - The legend shows the name of the value and the value of the newest point. When the pointer is on a point, it shows the date and the value of that point.
  - The chart colour comes from a design token (FR-UI-006).
- The personal-bests table and the calendar use the full width. A table scrolls inside its panel and clips no text.
- Update docs/design 11 §6, 13 §6 and 17 (the progress entry).

Out of scope: new progress values, a change of the personal-best rules, and the per-shot fire mode of the calendar share (change `simple-shot-trigger`).

## Impact
Requirements: FR-HIST-001, FR-HIST-002, FR-HIST-003, FR-HIST-004 (modified). Code: `oosst-core::progress` (sort by the start time), `crates/oosst-station/src/history/query.rs` (`started_utc`), `web/src/HistoryView.tsx` (sub-tabs), `web/src/ProgressPanel.tsx`, `web/src/progressData.ts`, `web/src/AnalysisCharts.tsx` (date axis and legend). The progress entry gets one field; the stored data does not change.
