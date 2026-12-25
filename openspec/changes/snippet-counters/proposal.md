## Why

The station counts the audio snippets that it does not store: the snippets over the limit of 300 (`snippets_capped`) and the snippets whose decision came too late (`snippets_dropped`). No view showed these counts, and a change of `snippets_dropped` alone was not sent to the clients. The architecture rule A10 forbids a silent loss.

## What Changes

- A change of `snippets_dropped` goes to the clients at once.
- The sound event log panel of the Coach view shows each count that is not 0.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `shot-detection`: FR-SHOT-009, the snippets that are not stored are visible.

## Impact

- `oosst-station`: `session_actor/storage.rs`.
- `web/`: `coach/SoundLogPanel.tsx`.
