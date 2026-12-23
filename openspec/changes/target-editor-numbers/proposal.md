# Proposal: target-editor-numbers

## Why

The number fields of the target editor changed the typed text after each key. The text `10.` became `10`, so the point went away, and `11.5` gave `115`. The core accepts such a ring diameter when the ring order stays valid. The target then gives wrong scores.

## What Changes

- Each number field keeps the typed text while the text gives the same number.

## Capabilities

### Modified Capabilities

- `scoring`: FR-SCO-008.

## Impact

- `web`: `TargetEditor.tsx`, `targetForm.ts`.
