# Proposal: edited-target-face

## Why

The browser loaded the target face only when the target id changed. After an edit of a custom target, an open Live or Coach view still drew the former rings and the former black in the next session, while the station scored the shots on the new rings.

## What Changes

- The views load the target face again for each session.
- The drawing buffer of the target view uses the definition of the target, not only its id.

## Capabilities

### Modified Capabilities

- `live-view`: FR-LIVE-001.

## Impact

- `web`: `App.tsx`, `TargetView.tsx`.
