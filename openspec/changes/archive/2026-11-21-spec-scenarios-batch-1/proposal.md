# Proposal

## Why

181 requirements still have the migration placeholder scenario ("the result satisfies the requirement text above"), so they cannot be checked (spec-consolidation phase 2, NFR-MAIN-005). This batch replaces the placeholders of the smallest capabilities with concrete scenarios that the existing tests and code show.

## What Changes

- Concrete requirement text and scenarios for FR-COACH-003, FR-MET-001, FR-MET-004, FR-MET-009, FR-MOD-001, FR-REP-001 and FR-REP-002. The placeholder scenario keeps its name (an OpenSpec MODIFIED block cannot drop a scenario) with concrete WHEN and THEN lines.
- `LIMIT` in `xtask/src/placeholders.rs` goes from 181 to 174.

No behaviour change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `coach-view`, `metrics`, `modes`, `replay`: the requirements above (MODIFIED).

## Impact

- `openspec/specs/` (after the archive) and `xtask/src/placeholders.rs`. No code change.
