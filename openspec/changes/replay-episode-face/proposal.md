# Proposal: replay-episode-face

## Why

In a session with a target swap, the replay of an episode without a shot always drew the first target face. The trace of an episode after the swap belongs to the second face, so the picture was wrong. The metrics of the episode were correct.

## What Changes

- The station gives the target of each episode (`target_id`).
- The History replay draws the episode on this target.

## Capabilities

### Modified Capabilities

- `replay`: FR-REP-005.

## Impact

- `crates/oosst-station/src/history/query.rs`, `web/src/recordedEpisode.ts`, `web/src/HistoryView.tsx`.
- Protocol: the episode rows and the episode route have the new field `target_id`. The stored data does not change.
- Docs: `docs/design/13` §6.1, `docs/design/17`.
