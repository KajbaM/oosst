## Why

The rule `react-hooks/set-state-in-effect` was off, because 56 places set a state at the start of an effect. The view then draws one time with the old state, for example with the notes of the former session. The changes `view-loads` to `tool-loads` moved most of these places. This change moves the rest and switches the rule on.

## What Changes

- The states that belong to one session or one shot use `useStateOf`: the notes, the shot drawer, the point of a correction, the result of the what-if panel, and the drafts of the colour and limit fields.
- The Live view reads its recorded metrics with `useLoad`.
- ESLint refuses a state change at the start of an effect. `TargetView.tsx` stays an exception (`openspec/GAPS.md`).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `coach-view`: FR-COACH-005 has one more scenario.

## Impact

- `web/src` and `web/eslint.config.js`. No change of the API.
