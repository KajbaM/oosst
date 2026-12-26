## Why
The code scanning of GitHub (CodeQL) had 17 alerts that were dismissed as false positives. 11 alerts name a handler that reads the request body as bytes and parses it in a second step. These handlers do not check the content type, but the other routes do. 4 alerts name a failure message of a test that prints the id of a session. 2 alerts name a parse of a client value that comes before the schema check: the settings patch and `calib.mpi_zero`. Because of this order, a refused settings patch can name only its first problem, without the name of the setting: "invalid value: integer `300`, expected u8". A dismissed alert also hides a later defect at the same place.

## What Changes
- Each handler with a JSON body takes the typed body from the JSON extractor (NFR-SEC-003). A body without the JSON content type gets 400 `invalid_args` on each of these routes.
- The recompute of a session and the start of the calibration wizard still accept a request without a body.
- `POST /api/v1/pairing/complete` and `/claim` do not change: they count the attempt before they read the body (FR-NET-003).
- A settings patch goes through the schema check before the parse. The answer names each refused setting and its limit: "$.d1.threshold: 300 is above the maximum 255".
- The arguments of `calib.mpi_zero`, and the preset and target documents of a client, go through the same check with the schema of their type. The error names the path of each refused field, for example `$.phases[0].kind`. Stored presets and targets load as before.
- A CodeQL model pack in the repository names the function of this check. CodeQL reports each parse of a client value without it.
- A failure message of the integration tests names the line of the test, not the path with the session id.

## Impact
Capability: nfr-security (NFR-SEC-003). Code: the handlers of the shooters, equipment, presets, targets, notes, calibration, pairing start, sessions and wizard routes, `settings/validate.rs`, the preset types and the target types in the core, and `.github/codeql/extensions`. The web page always sends the JSON content type, so it does not change. A script that sends no content type must add `Content-Type: application/json`.
