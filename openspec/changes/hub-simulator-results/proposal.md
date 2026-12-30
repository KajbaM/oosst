# Simulated results on the range hub

## Why

The ranking of the hub does not separate a session with the simulator from a session with the camera. When a lane runs the simulator, its result takes a place from the shooters with real shots. The ranking, the CSV file and the results image do not show that the shots are not real.

## What Changes

- A session with the simulator is in its own event, for example "10 m Air Pistol · simulator". It has its own ranking.
- The results board, the ranking, the CSV file, the print and the results image use the same event text.

## Capabilities

### Modified Capabilities

- `hub`: new requirement FR-HUB-026.

## Impact

`history/results.rs` (one more field of `GET /api/v1/history/results`), `web/src/hub/boardModel.ts`, `dayModel.ts`, `ranking.ts`, `ResultsBoard.tsx`, `ResultsView.tsx`; docs/13 §5.4, docs/17 §4.5. The core rule of the ranking and the stored data do not change.
