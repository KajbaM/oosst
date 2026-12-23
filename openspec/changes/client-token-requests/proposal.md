# Proposal: client-token-requests

## Why

Two requests of the web UI did not send the client token. On a paired tablet, the station answered them with 401. The nudge pad then showed the zero of the camera calibration and not the zero of the current calibration version, and "Cancel" and "Delete" of a taught shot failed.

## What Changes

- One function `stationFetch` sends each request with the client token.
- ESLint refuses a bare `fetch` in the UI, except in the pairing code and for `GET /api/v1/info`.

## Capabilities

### Modified Capabilities

- `calibration`: FR-CAL-012.

## Impact

- `web`: `api.ts`, `NudgePad.tsx`, `ShotTeaching.tsx`, the files with a direct `fetch`, `eslint.config.js`. No change of the API.
