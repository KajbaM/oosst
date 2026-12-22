# Proposal: phase-buttons-e2e

## Why

No test used the "Next phase" button and the "Sighters" button of the Live view (`openspec/GAPS.md`, batch 4). The unit tests checked only the commands.

## What Changes

- Two end-to-end tests: the button "Next phase" ends a sighting phase and starts the match, and the button "Sighters off" marks the next shots of free training as sighters.

## Capabilities

### Modified Capabilities

- `live-view`: FR-LIVE-006.

## Impact

- Tests only: `web/e2e/modes.spec.ts`. The gap entry is removed.
