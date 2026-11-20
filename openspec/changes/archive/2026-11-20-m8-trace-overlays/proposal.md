# Proposal

## Why

History replays one shot trace at a time. docs/13 §6.1 and docs/03 require an overlay of several shot traces aligned at the shot time: a compare of up to 10 selected shots (FR-REP-004) and an "All traces" view of a whole scope (FR-PAR-004), each trace either offset to its own shot point or in absolute coordinates. This change is a slice of `m8-analytics-history-exports-tools` (see its `audit.md`).

## What Changes

- Add `GET /api/v1/history/sessions/{id}/traces`. It returns the trace of each requested shot in a window around its shot time, with the shot point.
- Add a trace overlay mode to the History target:
  - "Compare": the shots that the user ticks in the shot list, at most 10.
  - "All traces": every valid shot of a scope (the selected shot's series, the selected shot's phase, or the session).
  - A position mode: "At shot point" (each trace moved so its shot point is at the target centre) or "Absolute".
  - Each trace has its own colour from the colour-blind-safe palette, and a legend lists the shot numbers.
- The overlay window is from −C (the History control time) to +`metrics.followthrough_ms` (schema default) around each shot.
- Move FR-REP-004 and FR-PAR-004 out of the umbrella delta specs.

Requirement ids: FR-REP-004, FR-PAR-004.

Out of scope:
- Overlays in the live view and the Coach composite.
- A "custom selection" across sessions (docs/13 §6.3 Composite).
- Animated replay of the overlay. The overlay shows the whole window.
- PNG/SVG export of the overlay (`m8-exports`).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `replay`: FR-REP-004 (ADDED).
- `analysis-parity`: FR-PAR-004 (ADDED).

## Impact

- `crates/oosst-station`: the traces route, its access row (read), and a history query.
- `web/src/`: an overlay data module, `TargetView` (an `overlays` prop), `ShotTable` (an optional compare tick column), `HistoryView` (the overlay controls), i18n strings, Vitest and Playwright tests.
- `oosst-spec/docs/13` §6.1 and `docs/17` (the traces route).
