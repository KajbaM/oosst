## Why

A review on 2026-12-25 found parts of the History view that did not follow the session.

1. After a recalibration, a new shot delay or "Refresh history", the shots moved, but the overlay traces, the scope graphs and the episodes stayed at their old positions.
2. When a device showed a session that waited for Start, and another device started it, the view stayed at "CREATED" without shots.
3. "Refresh history" and an import did not change the Progress tab. An import from the Progress tab showed nothing.
4. In a session with a target swap, the scope graphs scored all shots on the first target. The expected total of a precision and rapid fire session was wrong.

## What Changes

- Each refresh reads all parts of the open session and the progress data again.
- The view reads a session that starts again, until the library has the start.
- An import opens the Sessions tab with the imported session.
- The scope graphs use the shots on the target of the selected shot, as the target view does, and name this target. The model session gives the shots on its first target.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `replay`: FR-REP-001, three scenarios.
- `history`: FR-HIST-002, one scenario.
- `analysis-parity`: FR-PAR-005, one scenario.

## Impact

- `web/src/` (`HistoryView.tsx`, `ScopeGraphs.tsx`, `ProgressPanel.tsx`, `recordedEpisode.ts`). No change of the station.
