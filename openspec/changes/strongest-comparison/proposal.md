## Why

With an imported file, the choice "Comparison" of the share image can have more than 100 results. The user must then search for a result that shows the session well (issue #604).

## What Changes

- The choice "Comparison" has a new entry "Automatic: the strongest comparison". The core selects the competition in which the session has a score equal to or higher than the largest share of the athletes.
- When the session is behind all athletes of each competition, the core selects the record with the highest percent.
- The comparison stays off until the user selects it.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `replay`: the automatic selection of the comparison (FR-REP-011).

## Impact

- Core: `comparison.rs`, the new field `strongest` of a comparison.
- Web: the share dialog.
