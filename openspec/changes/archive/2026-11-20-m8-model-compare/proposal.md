# Proposal

## Why

Classic trainers compare a training with a model session and lets the user change the shot moment after the fact (docs/03 FR-PAR-006, FR-PAR-014). OOSST has the scope graphs (`m8-scope-graphs`) but no model overlay, and the shot delay (`shot.delay_us`) applies only live. This change is a slice of `m8-analytics-history-exports-tools` (see its `audit.md`).

## What Changes

- Add a "Model" select to the scope graphs panel. The user picks another saved session; its scope curves (all valid shots) show as a second, dashed series on the Distance, Coordination, Shift and Speed graphs.
- Add `POST /api/v1/sessions/{id}/shot-delay` `{delay_us}` for a stored session: each audio shot moves by the change of the delay, gets its position from the stored samples at the new time, and the recompute job rescores it and derives the totals and metrics again, with an audit entry per changed shot. The session stores the delay it uses.
- Add a "Shot delay" control to the History session header for the owner role.
- Move FR-PAR-006 and FR-PAR-014 out of the umbrella delta spec `analysis-parity`.

Requirement ids: FR-PAR-006, FR-PAR-014.

Out of scope:
- A model across shooters or a coach reference library. The model is any saved session.
- A shot delay for an active session (it uses the session settings).
- Model curves on the Intervals and Probability graphs (docs/11 §5 lists only Distance, Coordination, Shift and Speed).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `analysis-parity`: FR-PAR-006 (ADDED), FR-PAR-014 (ADDED).

## Impact

- `crates/oosst-station`: the shot-delay history job and route (owner access), the snapshot field `shot_delay_us`.
- `web/src/`: the model select and series in `ScopeGraphs.tsx`, the shot delay control in `HistoryView`, the access control entry, i18n, Vitest and Playwright tests.
- `oosst-spec/docs/09` §6.1, `docs/13` §6.3 and `docs/17`.
