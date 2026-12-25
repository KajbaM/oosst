## Why

The help text of "Scoring and metrics" said that a metric change also applies to a History recompute. This is not correct. A stored session keeps the `metrics.*` values of its start, and a recompute uses these values (FR-MET-002). Only the control time comes from the request. The user reference and three design documents had the same error.

## What Changes

- The help text says that a metric change applies to the next session and that a stored session keeps its metric settings.
- The user reference says how to see a saved session with a different control time.
- `docs/design/16` §6 names the events that really start a recompute.
- The change `aiming-time-whole-run` said that a session keeps a wrong stored aiming time until the user recomputes it. The station does this at its start, with each new core version. The proposal and the changelog now say this.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `settings`: FR-SET-006, a corrected scenario.

## Impact

- `web/src/i18n.ts`, `docs/user/use/metrics-reference.md`, `docs/design/11`, `13` and `16`. The behaviour does not change.
