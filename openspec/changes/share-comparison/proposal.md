## Why

Users want to compare a training session with world records and with the results of competitions in the share image (issue #604). The share image shows only facts of the session itself.

## What Changes

- OOSST has a small file of public results: the world records and the complete qualification results of the Olympic Games Paris 2024 for five events. The file has no names of athletes, and each result has its source.
- The share image can show one comparison: the place in the competition, or the percent of the record. It is off until the user selects it.
- OOSST reads no data from the internet. The import of an own file and a download are not in this change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `replay`: a new requirement for the comparison in the share image (FR-REP-011).

## Impact

- Data: `data/comparisons.json` (new).
- Core: `comparison.rs` (new). WASM: `session_comparisons_json`.
- Web: the share dialog and the share image.
