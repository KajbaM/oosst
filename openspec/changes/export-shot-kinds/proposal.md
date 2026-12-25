## Why

A review on 2026-12-25 found two defects of the session exports.

1. The trace CSV of a match with sighters had two traces with `shot` = 1, because sighters and match shots both start at 1. A reader could not separate them.
2. The JSON summary had a series with a total for calibration shots. Calibration shots do not count in series (FR-CAL-010), and the session summary does not have this series.

## What Changes

- The trace CSV has a new last column `kind`.
- The JSON summary has no series for calibration shots. The shots stay in its shot list.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `data-storage`: FR-DATA-004, the scenario of the trace CSV and one new scenario.

## Impact

- `crates/oosst-core/src/export.rs`, `web/src/exports.ts`. The new column is the last one, so a program that reads the columns by position still works.
