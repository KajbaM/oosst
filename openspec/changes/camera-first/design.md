## Context

The dialog reads the settings and compares the scale of the camera before `POST /api/v1/session`. The station does the same check. The readiness of the station (`GET /api/v1/readiness`) has the state of each item already.

## Decisions

- **The dialog uses the readiness of the station.** It has the same facts and the same texts as the readiness list. A second set of rules in the web UI can differ from the station (A2).
- **The lines are information, not a lock.** "Create session" stays active, and the station decides. The readiness and the check of the station use different records of the calibration, so a lock in the UI could refuse a session that the station accepts.
- **Each new dialog starts with the camera.** The alternative was to remember the last choice. Then one session with the simulator would hide the camera from a user who only tried OOSST.
- **"More details" opens by itself when a shooter or a discipline is selected.** The choice of the last session stays in the dialog. A closed part would hide who the new session belongs to.
- **The API keeps its default.** A client that sends no `input_mode` gets the simulator as before.
