# Proposal: report-notes

## Why

The PDF session report put each coach note on one line. A long note continued outside the page, so the reader lost its end, and no message told it (A10). Letters such as `č`, `š`, `ž` and `€` printed as `?`, also in the names of shooters.

## What Changes

- A long text of the report continues on the next line, inside the margins. A line end in a note stays.
- The PDF font has the letters of the standard Helvetica set. A letter that the font does not have prints as its base letter.

## Capabilities

### Modified Capabilities

- `analysis-parity`: FR-PAR-015.

## Impact

- `web`: `tools/print/pdfText.ts` (new), `tools/print/pdfWriter.ts`, `report/sessionReport.ts`. The target print uses the same writer.
- `docs/design/13` §8.
