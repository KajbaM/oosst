# Proposal: target-view-counts

## Why

An excluded shot stays on the target, but it does not count in the statistics. The target view still used it for the mean point of impact, the group circles, the extreme spread and the colours by distance from the group. The session graphs still had its score and its interval. An unscored shot was a score of 0 in the graph. The series strip and the distance panel of the Live view had its score in the series total, the session total and the average, and they also added the sighters to the session total of a match. Also, the choice of a series or a shot on the target stayed after a new session. After a session with four series and the choice "Series 4", the target of the next session showed no shot.

## What Changes

- The group values of the target view and the session graphs in Live and History use only the shots that count in the statistics. The core rule decides.
- The series strip and the distance panel use the counted shots of the series, and the result shots for the session total and the average (FR-SCO-005). An excluded shot keeps its dot.
- The choice of a series or a shot on the target ends with the session, in the Live view and in the Coach view, also in the composite.

## Capabilities

### Modified Capabilities

- `sessions`: FR-SES-005.
- `live-view`: FR-LIVE-003.

## Impact

- `web`: `TargetView.tsx`, `ShotSummary.tsx`, `App.tsx`, `HistoryView.tsx`, `coach/panels.tsx`, `coach/CalibrationPanel.tsx`.
- No API change.
