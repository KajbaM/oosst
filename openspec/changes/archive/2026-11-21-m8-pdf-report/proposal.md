# Proposal

## Why

Coaches keep printed session records (docs/13 §8, FR-PAR-015, and the PDF parts of FR-DATA-004 and FR-REP-007). History exports CSV, JSON, images and the session file, but no report. This is the last export slice of `m8-analytics-history-exports-tools`.

## What Changes

- A client-side report builder (`web/src/report/`) makes A4 pages as the drawing list of the target print tool, and the existing PDF writer (`tools/print/pdfWriter.ts`) writes them. Sections, each selectable:
  - **General info:** shooter, date, discipline, session mode, equipment, target, total and series scores (from the core statistics).
  - **All shots on one target:** the target face with every valid shot, the MPI and the extreme spread (core `group_summary_json`).
  - **Series with shot details:** per series a small target with its shots and the shot table (number, time, score, direction, the default metric columns).
  - **Graphs:** the score trend with the moving average (core `metric_trend_json`) and the correlation of aiming time against score with the core regression line, r and n.
  - **Coach notes:** the annotations of the session.
- The Export menu of History gets "Report (PDF)". It opens a small dialog with a checkbox per section (all on by default) and Download.
- FR-PAR-015 moves from the umbrella to this change; FR-DATA-004 and FR-REP-007 get their PDF scenarios done and move to the main specs.

Requirement ids: FR-PAR-015, FR-DATA-004, FR-REP-007.

Out of scope:
- Colour in the PDF. The writer is greyscale; the report is for printing.
- Charts other than the score trend and the correlation.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `analysis-parity`: FR-PAR-015 (ADDED).
- `data-storage`: FR-DATA-004 (ADDED, from the umbrella, complete).
- `replay`: FR-REP-007 (ADDED, from the umbrella, complete).

## Impact

- `web/src/report/` (new: layout, sections), `SessionExport.tsx`, i18n, Vitest and Playwright tests.
- `oosst-spec/docs/13` §8. No station or core change.
