# Proposal

## Why

Shooters and coaches need their data outside OOSST: in a spreadsheet, in other tools, and as a picture to share (docs/16 §7, FR-DATA-004, FR-REP-007). History shows the data, but the only export now is the preset JSON and the target print. This change is slice 7 of `m8-analytics-history-exports-tools` (see its `audit.md`).

## What Changes

- The core writes the export files (A2): CSV of the shots, CSV of the trace and the JSON summary. The browser calls the core through WASM, so the same code serves the station UI and a later browser-only mode.
- CSV of the shots: one row per shot with the docs/16 §7 columns and one column per metric key. The decimal score is formatted from tenths (A16).
- CSV of the trace: the samples of the selected shot, or of every valid shot when no shot is selected, from −C to +follow-through.
- JSON summary: session metadata, series, shots and metrics, with a `schema` field (A12) and the core version (A9). No raw streams.
- PNG of the History target canvas, and SVG of the target face with the shots in true mm.
- An Export menu in the History session header (the replay view, FR-REP-007).
- Concrete scenarios for FR-DATA-004 and FR-REP-007 in the umbrella delta spec. Both requirements stay in the umbrella: the PDF report (`m8-pdf-report`) and the `.oosst` file (`m8-oosst-archive`) are still missing.

Requirement ids: FR-DATA-004, FR-REP-007 (CSV, JSON, PNG and SVG parts).

Out of scope:
- PDF report and `.oosst` export and import.
- Settings JSON export and import (FR-SET-011): `m8-settings-transfer`.
- PNG and SVG of the charts.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None in this change. The umbrella `m8-analytics-history-exports-tools` gets concrete scenarios for FR-DATA-004 and FR-REP-007 (`data-storage`, `replay`).

## Impact

- `crates/oosst-core/src/export.rs` (new), `crates/oosst-wasm` (three `*_json` exports).
- `web/src/`: export module, Export menu in `HistoryView.tsx`, SVG target writer that reuses `tools/print/svgWriter.ts`, i18n, Vitest and Playwright tests.
- `oosst-spec/docs/13` §6.3 and `docs/16` §7 (implementation notes). No station change and no data format change of the store.
