# Proposal

## Why

FR-LIVE-009 (quick replay of the last shot) works: Space or "Replay trace" replays the last shot on the live target, and auto-replay starts after the post-shot window (docs/13 §5.1). The gap audit of `m8-analytics-history-exports-tools` found no test with the requirement id, so the requirement is not traceable (AGENTS.md workflow rule 3).

## What Changes

- A Playwright test `FR-LIVE-009 Space replays the last shot on the live target and pauses it`.
- Move FR-LIVE-009 from the umbrella delta spec `live-view` to this change, with concrete scenarios. The umbrella spec file has no other requirement and is deleted.
- docs/13 §5.1 note: the "overlay" of FR-LIVE-009 is the replay on the live target, not a separate window (the reading of the gap audit).

Requirement ids: FR-LIVE-009.

Out of scope: a separate replay window.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `live-view`: FR-LIVE-009 (ADDED).

## Impact

- `web/e2e/ui.spec.ts`, `oosst-spec/docs/13` §5.1. No code change.
