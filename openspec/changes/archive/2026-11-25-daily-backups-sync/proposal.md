# Proposal

## Why

FR-DATA-006 (automatic daily backups, 7 kept, restore) is implemented with the data page (FR-SET-009, `data_api::spawn_daily`, `history/backups.rs`) and tested, but it was still an ADDED placeholder in the `m9-hardening-release` umbrella (spec-consolidation 2.3: umbrellas keep only open ids).

## What Changes

- FR-DATA-006 moves to `openspec/specs/data-storage` with concrete scenarios from the existing tests; the umbrella delta drops it.
- The tests that prove it carry the id.

## Capabilities

### New Capabilities

None. `data-storage` gets the requirement (ADDED).

## Impact

`openspec/specs/data-storage/spec.md`, `openspec/changes/m9-hardening-release/specs/data-storage/spec.md`, test names.
