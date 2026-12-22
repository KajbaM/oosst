# Design: api-route-check

## Decisions

- **One table in docs/17 §4.10.** The text of §4 uses short forms such as `…/retry`. A test cannot read these short forms reliably. A table with full paths is easy to read for a person and for a test. The command table of docs/17 §3.7 has a test of the same type.
- **The router is read from its source.** `axum` gives no list of the routes of a router. `api_route_tests.rs` read the write routes from the source of `fn router` before this change. The test uses the same function for all methods.
- **Planned routes stay in the document.** They are design decisions, not errors. The table "Planned routes" makes them different from the routes that exist. The test fails when a planned route exists.

## Not in this change

- The planned routes, for example `DELETE /api/v1/shooters/{id}`. `openspec/GAPS.md` keeps them.
