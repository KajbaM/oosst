# Proposal: live-view-choices

## Why

A review of the Live and History views found five defects. A state message reset the target that the user had selected in the New session dialog, for example after a short loss of the network. After an exclusion in Live, the metric columns of the other shots kept their old values until the next shot. The link to a shot also applied to other sessions: History opened an older session, and it did not select the last shot of a session from the list. The shortcut of the nudge pad opened the pad for an ended session, and it had no visible effect in the other views.

## What Changes

- The New session dialog keeps the selected target until the session or its target changes.
- The Live view reads the metrics again after a `shot.metrics_patch`.
- A link from Live applies only to its shot in the live session. Without a link, History opens the most recent session, and a session of the list opens with its last shot.
- The shortcut K opens the nudge pad in the Live view, and only when the button of the pad is available.

## Capabilities

### Modified Capabilities

- `sessions`: FR-SES-001, FR-SES-005.
- `replay`: FR-REP-001.

## Impact

- `web`: `App.tsx`, `HistoryView.tsx`.
- No API change.
