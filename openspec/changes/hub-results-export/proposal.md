# Print and export of the results on the range hub

## Why

The hub shows the ranking of a day (FR-HUB-011), but the result list stays on the screen. A club puts the list on the notice board, sends it to the shooters, or continues with it in a spreadsheet. Now a person must copy it by hand.

## What Changes

- "Print" in the view Results: the list on paper or as a PDF file from the print dialog of the browser.
- "Export" in the view Results: the list as a CSV file, also with a decimal comma.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `hub`: new requirement FR-HUB-012.

## Impact

`crates/oosst-core/src/export/results.rs` (new), `oosst-wasm`, `web/src/exports.ts`, `web/src/hub/`, docs/13 §5.4, docs/16 §7, the user documentation.
