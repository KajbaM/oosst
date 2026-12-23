# Proposal: correction-same-shot

## Why

"Adjust last shot" showed the last shot of the list, also when this shot was excluded. The station corrects the last shot that counts. So the user saw a correction of shot 6, and the station moved shot 5 to the selected point and stored a wrong zero. In the Coach view, the selected point also stayed when a new shot came. The station then moved the new shot to the point of the former shot.

## What Changes

- The Live view and the Coach view correct the last shot that counts.
- The Coach view removes the point when another shot is the last one.
- The request has the number of the shot. The station refuses the request with 409 when another shot is the last one now.
- The arrow keys in a note text do not move the corrected shot.
- History does not offer the correction of an excluded shot, which the station refuses.

## Capabilities

### Modified Capabilities

- `calibration`: FR-CAL-011.

## Impact

- `web`: `App.tsx`, `CalibrationPanel.tsx`, `ShotCorrection.tsx`, `HistoryView.tsx`.
- `oosst-station`: `POST /api/v1/session/correct-shot` has the optional field `shot_number` (docs/17 §4.4).
