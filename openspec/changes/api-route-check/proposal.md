# Proposal: api-route-check

## Why

`openspec/GAPS.md` says that no test checks that every route of docs/17 §4 exists (FR-NET-008). A comparison of docs/17 §4 with the station on 2026-12-22 shows that the document is not correct:

- It names 7 routes that the station does not have, for example `PATCH /api/v1/settings` and `POST /api/v1/import`. For 4 of them, the station has another route for the same function.
- It has no full path for 26 routes that the station has, for example `GET /api/v1/sessions/{id}/audit`.

## What Changes

- docs/17 has a new section 4.10 with each route, its methods and its role class, and a list of the planned routes.
- The text of docs/17 §4 names the routes that exist. A route that does not exist has the mark "Planned".
- A test compares docs/17 §4.10 with the permission table and with the router. It also checks each route that the text of docs/17 names.

## Capabilities

### Modified Capabilities

- `network`: FR-NET-008.

## Impact

- `docs/design/17-api-and-protocol.md`, `crates/oosst-station/src/api_route_tests.rs`, `openspec/GAPS.md`.
- No route changes. The behaviour of the station does not change.
