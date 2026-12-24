## Why

The New session dialog selects the simulator. A user who trains with a gun must change the input source for each session. When the user forgets it, OOSST shows simulated shots.

The dialog has 10 fields. The input source is the last one, below the visible part of a 1280 × 800 window.

The dialog tells about a missing camera or a missing scale only after "Create session", with one error at a time.

## What Changes

- The input source "Camera" is the first choice of the dialog. Each new dialog starts with it.
- The input source, the target, the mode and the session name come first. The other fields are in "More details", which is closed at first. This browser keeps its state.
- With the input source "Camera", the dialog shows each item that is missing: the camera, the microphone and the calibration. Each line has a button that opens the correct settings.
- The web UI has no copy of the station checks any more. The station answers with the reason when it refuses the session.
- The hint text of the camera does not tell the user to start the sound capture. The microphone opens when the session starts.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `sessions`: FR-SES-001 gets the first choice and the lines of the missing items.

## Impact

- `web/src/App.tsx`, the new `web/src/SessionInputSource.tsx` and `web/src/SessionMoreDetails.tsx`, `web/src/i18n.ts`, `web/src/styles.css`.
- `docs/user/quick-start.md`, `docs/user/use/sessions.md`, `docs/design/13-ui-ux-specification.md`.
- The API does not change. `POST /api/v1/session` without `input_mode` keeps its value `simulator`.
