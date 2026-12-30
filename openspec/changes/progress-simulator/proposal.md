# Simulator sessions are no training

## Why

The Progress tab of History counts the sessions with the simulator. A new user often tries the simulator first. Its shots then stay in the personal bests, in the progress chart and in the training calendar. The user cannot reach a simulated best with real shots, and must delete the session to remove it. The share image has the same defect: a simulated session can take the "personal best" from a real one. The PDF report does not tell that the shots are not real.

## What Changes

- The progress chart, the personal bests and the training calendar leave out the sessions with the simulator.
- When the filters show such sessions, a check box tells their number and includes them. This browser keeps the choice.
- The share image compares a camera session with camera sessions, and a simulator session with simulator sessions.
- The PDF report of a simulator session has the line "Input source: simulator".

## Capabilities

### Modified Capabilities

- `history`: new requirement FR-HIST-006.

## Impact

`history/read.rs` (one more field of `GET /api/v1/history/progress`), `ProgressPanel.tsx`, `progressData.ts`, `ShareDialog.tsx`, `reportData.ts`; docs/11 §6, docs/13 §1.1 and §6, docs/17 §4. The stored data does not change.
