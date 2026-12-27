## Why
The project owner asked on 2026-12-27 for a switch between decimal and integer scores. The switch existed as a button with the sign `#` in the Live view, and only the last-shot card and the shot tables followed it. The statistics, the History list, the progress and the target always showed decimal scores.

## What Changes
- A labelled switch **Decimal | Integer** replaces the `#` button. It is in the Live, Coach and History views, in the hub, and in Settings → Scoring and display, also in the simple mode.
- Each score of the browser follows the switch: shots, totals, averages, best and worst values, series, trend, progress, personal bests, session comparison and the PDF report.
- In the integer mode the core counts whole points. An average or a personal best is thus a result of integer scoring, and not a rounded decimal result.
- The values that need the tenths stay decimal: the decimal distribution, the correlation and timing-shift charts, the score chance and the preview of a shot correction.

## Impact
Capability: scoring (FR-SCO-010). Code: `crates/oosst-core/src/{session_stats,progress}.rs`, `crates/oosst-wasm/src/lib.rs`, `crates/oosst-station/src/history/mod.rs` (new fields of the progress entries), `web/src/`. No change of the stored data or the settings.
