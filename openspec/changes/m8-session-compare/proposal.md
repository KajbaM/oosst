# Proposal

## Why

Coaches compare a training with another session: the totals, the group and the hold values side by side, and the curves of the scope graphs (docs/11 §6, FR-HIST-005). History shows one session at a time; the scope graphs can overlay a model (`m8-model-compare`) but the values are not compared. This change is the last History slice of `m8-analytics-history-exports-tools` (see its `audit.md`).

## What Changes

- A "Compare" panel in the History session view: the user picks a second saved session. The panel shows the session info values of both sessions (docs/11 §4: n, totals, averages, inner tens, MPI, ES, MR, R50, SD, MEC, aim stability, aim accuracy, duration, time per shot, interval stability) and the mean of each visible metric, with the difference.
- The values of both sessions come from the core (`session_statistics_json` over the valid shots and the metric rows of each session).
- "Use as model" puts the second session into the model select of the scope graphs (FR-PAR-006), so the curves overlay.
- Move FR-HIST-005 out of the umbrella delta spec `history`.

Requirement ids: FR-HIST-005.

Out of scope:
- Comparing more than two sessions.
- Comparing sessions of different targets on one plot (the table works; the target view stays per session).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `history`: FR-HIST-005 (ADDED).

## Impact

- `web/src/`: `SessionCompare.tsx` and a data module, the lifted model state between `SessionCompare` and `ScopeGraphs`, i18n, Vitest and Playwright tests.
- `oosst-spec/docs/13` §6 (the Compare panel). No station or core change.
