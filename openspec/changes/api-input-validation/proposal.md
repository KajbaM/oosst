# Proposal: api-input-validation

## Why

NFR-SEC-003 (Must) says that the station refuses each invalid API input with 400 `invalid_args` and no change. `openspec/GAPS.md` said that no test checks this for each route. A probe of all write routes on 2026-12-22 found routes that accept an invalid body:

- `POST /api/v1/audio/start` with an unknown field started the microphone with the default values.
- `POST /api/v1/session` with the body `[]` created a session. `PATCH /api/v1/settings/app`, `PUT /api/v1/settings/trace`, `POST /api/v1/audio/what-if` and `POST /api/v1/audio/start` also accepted `[]`.
- `PUT /api/v1/settings/trace` ignored an unknown field and stored the default value.
- A body that is not JSON, and a wrong value in the path or in the query, got a plain text answer without an error code.

A Raspberry Pi station and a hub serve this API on the LAN.

## What Changes

- The station refuses a request body that is not a JSON object before a handler reads it.
- `POST /api/v1/audio/start` and `PUT /api/v1/settings/trace` refuse an unknown field. `PUT /api/v1/settings/trace` needs `outside_hold_ms`.
- Each 400 answer has a JSON body. A plain text 400 or 415 becomes 400 `invalid_args`.
- The web client shows the message of the error body, not the JSON text.
- A test sends invalid bodies to each write route. It reads the routes from the router, so it also covers new routes.

## Capabilities

### Modified Capabilities

- `nfr-security`: NFR-SEC-003 gets the scenario for each write route and the scenario for path and query values.

## Impact

- `crates/oosst-station/src/main.rs`, `audio.rs`, `api_route_tests.rs`; `web/src/api.ts`, `importPlan.ts`; docs/17 §4.
- A client that sent an array, an unknown field or `PUT /api/v1/settings/trace` with `{}` now gets 400. The web client and the hub do not do this.
