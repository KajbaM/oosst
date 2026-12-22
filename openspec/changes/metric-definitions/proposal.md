# Proposal: metric-definitions

## Why

`openspec/GAPS.md` had eight differences between docs/11 and the metrics code, found when the user metrics reference was written. Two of them change what the user sees: the averages contained the follow-through of live-fire shots, where the recoil moves the aim, and the DA value had the name "Distance to centre" also when the DA setting measured another distance. The default columns of the shot table were a list in the web code, against A3.

## What Changes

- The metric row of each shot has the flag `recoil`. It is true for a shot with the fire mode `cartridge`. The averages leave out the follow-through values of such a shot (FR-MET-001, FR-MET-005, docs/11 §2.5).
- History shows a note when the selected shot has recoil and a follow-through value is visible.
- The registry name of `da_mm` is "DA distance", the name of its setting. The help text gives the three options (FR-MET-009).
- The core defines the default columns of the shot table (`SHOT_TABLE_COLUMNS`), and `oosst-wasm` gives them to the UI (A3).
- The trace value `ef_trace` has one name in the UI, "Elliptical factor (traces)".
- The design documents use the registry keys, and they give the S2 window for L250, the fixed S1 window and the gap limit of the metrics as the code has them.

## Capabilities

### Modified Capabilities

- `metrics`: FR-MET-001, FR-MET-005, FR-MET-009.

## Impact

- Core metrics and statistics, station shot and History rows, `oosst-wasm`, the shot table and the History view.
- The averages of follow-through values change for sessions with live-fire cartridge shots. No stored value changes, and no migration is necessary: a History read computes the rows again.
- docs/01, docs/03, docs/08 §6.3, docs/11, docs/16, docs/17 §3.6, the user metrics reference and `openspec/GAPS.md`.
