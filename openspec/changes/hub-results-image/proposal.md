# Share image of the results

## Why

A club publishes the results of a competition on social media. The station makes an image of one session (FR-REP-010), but the hub has only a print and a CSV file for the ranking.

## What Changes

- "Share image" in the view Results makes an image of the ranking in the look of the session image.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `hub`: new requirement FR-HUB-018.

## Impact

`web/src/hub/`, `web/src/share/` (the shared parts of both images are in `imageParts.ts` and `ShareActions.tsx`), docs/13 §5.4, the user page of the range hub.
