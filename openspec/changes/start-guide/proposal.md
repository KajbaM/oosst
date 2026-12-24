## Why

The project owner asked for an onboarding with steps that are as simple as possible, and for the best way to show the functions to a new user (2026-12-24).

After the installation, the Live view showed an empty target and the line "No camera is selected". A new user had to know that the simulator exists, open the New session dialog, change the input source and create the session. The quick start needs 10 steps for this. The way to a working camera was a search through three groups of the settings.

## What Changes

- Before the first session, the Live view of a station without a complete camera setup shows a start guide with two choices:
  - "Try a demo" starts a session with the simulated shooter at once.
  - "Set up my camera" shows the steps camera, microphone and calibration with their state, and one button for the next step.
- The demo session has a short notice: what the trace, the shots and the replay show, and a button that ends the demo and opens the camera settings.
- The user can hide the guide. This browser keeps the choice.
- The guide takes the place of the readiness line of the Live view.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `ui-general`: FR-UI-010 (new), the start guide.
- `sessions`: FR-SES-001, "Try a demo" also creates a session.
- `profiles`: FR-PRO-003, no readiness line while the guide shows.

## Impact

- Web UI only. The demo uses `POST /api/v1/session` as it is. No new station function and no new data.
