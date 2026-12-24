## Context

The project owner removed the readiness card from the Live view on 2026-12-16, because it used the top half of the view (`live-readiness-popover`). The guide must not repeat that error.

## Decisions

1. **A running demo, not a tour with bubbles.** A tour explains controls before the user has a reason to use them. The demo shows the result first: a trace, a shot, a score. Three short sentences beside it are sufficient.
2. **One band, only for a new station.** The guide is one band of about 100 px at 1366 px width. It shows only when no session exists since the start of the station, the client may create a session and run the wizard, and the camera, the microphone or the calibration is `fail`. A user with a complete setup never sees it.
3. **One button for the next step.** The guide shows all steps, but a button only for the first open one. The list of the steps and the rule are those of the New session dialog (`missingForCamera`), so both agree.
4. **The preset of the demo is `free_training`.** The default preset of the station can wait for Start. The demo must run at once.
5. **The browser knows the demo by the session id** (`oosst.v1.view.live.demo_session`). The station has no new state, and the title of the session can change with the language.

## Risks

- The demo session stays in History like each simulator session. Its name is "Demo", and the user can delete it.
