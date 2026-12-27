## Why

A review of History on 2026-12-27 found values that are wrong or that do not follow the settings:

- After a crash, a 25 m session shows the total of 10 shots as its best series, because its real series have 5 shots.
- The "Shot delay" control shows 0 when the session used the delay of the settings. A user who enters the shown value moves the shots.
- "All traces" fails for a session with more than 200 shots.
- The setting "Moving average window" does not change the trend of the score.
- A recalibration fails while an excluded shot is selected.
- After an import, the shooter filter shows the id of a new shooter.
- The progress values include the follow-through of shots with recoil. docs/11 §2.5 leaves these values out of the averages.

## What Changes

- The series of a session without a summary come from the series numbers of its shots.
- The session detail has `shot_delays_us`: the delay of each fire kind that the session used.
- History reads the traces of a long session with more than one request.
- The trend of the score uses the setting, in the statistics and in the PDF report.
- The recalibration does not use a shot that does not count.
- History reads the shooters again after an import.
- The progress values leave out the follow-through values of shots with recoil.

## Capabilities

### Modified Capabilities
- `history`: the metrics of the progress route (FR-HIST-004).
- `analysis-parity`: traces of a long session (FR-PAR-004), and the shown shot delay (FR-PAR-014).
- `metrics`: the window of the score trend (FR-MET-007).
- `calibration`: a recalibration with an excluded shot (FR-CAL-014).

The scenario "Session without a summary" of FR-SES-007 is in the open change `full-series-size`, which already modifies this requirement.

## Impact

- Core: `is_follow_through` in the metric registry. WASM: the argument `trend_window` of `session_statistics_json`.
- Station: `history/mod.rs`. No schema change: the new field is only in the answer of the session detail.
- Web: `HistoryView.tsx`, `SessionStats.tsx`, the PDF report and the trace export.
