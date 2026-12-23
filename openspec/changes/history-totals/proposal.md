# Proposal: history-totals

## Why

The History totals had three defects. The session list, the personal bests and the PDF report counted the sighters: a 60-shot qualification with 10 sighters had a total of 70 shots. The series were groups of 10 shots over all shots, so a deleted shot or a sighter moved the limits of each later series. A shot out of the time window counted with its score under the `zero` policy. The session list and the Progress view also stopped at the newest 500 sessions without a sign, and the Progress view showed an empty page when its data did not load.

## What Changes

- The core defines the result of a session: its match shots, else its practice shots.
- The session list, the progress values, the personal bests, the statistics, the report and the exports use the counted values and the series of the session.
- The training volume still counts each shot.
- The info panel has the scope "Result" as the first scope when the session has other shots.
- The target SVG and the series of the JSON summary leave out excluded and unscored shots.
- The session list and the Progress view have all sessions. The Progress view shows a load error.

## Capabilities

### Modified Capabilities

- `scoring`: FR-SCO-005.
- `history`: FR-HIST-003, FR-HIST-002.
- `analysis-parity`: FR-PAR-007.

## Impact

- `oosst-core`: `analysis.rs`, `session_stats.rs`, `progress.rs`, `export.rs`, `session/preset.rs`.
- `oosst-station`: `history/mod.rs`, `session_actor/view.rs`.
- `web`: `shotNumbers.ts`, `statsScope.ts`, `GroupStatistics.tsx`, `ProgressPanel.tsx`, `report/reportData.ts`, `exports.ts`.
- `testdata/storage/history-v12.expected.json`: the recorded series of one session had the old groups of 10 shots. The value is now the series of the session summary.
- `docs/design/11` §6, `docs/design/17` §4.2. New fields only; no schema change.
