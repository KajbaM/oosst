# Proposal: export-waits-metrics

## Why

The user could export a session before the browser had its shot metrics, or after the metrics request failed. The shots CSV, the JSON summary and the PDF report then had empty metric values, and no message told it (A10). After a change of the control time, a fast export had the metrics of the old control time.

## What Changes

- The entries "Shots (CSV)", "Summary (JSON)" and "Report (PDF)" are disabled until the metrics for the selected control time are loaded.
- The report shortcut (Ctrl+P) shows a message when the metrics are not loaded.

## Capabilities

### Modified Capabilities

- `data-storage`: FR-DATA-004.

## Impact

- `web`: `SessionExport.tsx`, `HistoryView.tsx`, `i18n.ts`.
- `docs/design/16` §7.
