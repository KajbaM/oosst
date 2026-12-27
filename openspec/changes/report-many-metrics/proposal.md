## Why

The series tables of the PDF report give each column the same part of the page width. With many visible metrics, for example all of them, the columns are narrower than their texts, so the values are on each other and nobody can read them.

## What Changes

- The width of a column comes from its texts.
- The columns that do not fit in the page width go to the next part of the table. Each part starts with the shot number.

## Capabilities

### Modified Capabilities
- `analysis-parity`: wide series tables of the PDF report (FR-PAR-015).

## Impact

- Web: `report/sessionReport.ts`. A report with a few metrics does not change.
