# Network: delta of api-route-check

## MODIFIED Requirements

### Requirement: FR-NET-008 REST API per 17 §4
The station SHALL serve the REST API of `17` §4 under `/api/v1`. A client that is not on the loopback address SHALL need a client token, except for the public routes (UI files, `GET /api/v1/info`, pairing). Each error SHALL use the matching HTTP status and the body `{"error":{"code","message","details"}}`.

Priority: M (Must) · Milestone: M4–M8 · Ref: 17 §4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a client sends invalid shooter bodies to `POST /api/v1/shooters`, and asks for an unknown shooter id (`crates/oosst-station/tests/shooters_api.rs`)
- **THEN** each invalid body gets 400 with `error.code` `invalid_args`, a string `error.message` and the refused field in `error.details.field`, and the unknown id gets 404 with `error.code` `not_found`

#### Scenario: A remote client without a token
- **WHEN** a client at `192.168.1.20` without a token calls the station (`crates/oosst-station/src/ws_lan_tests.rs`)
- **THEN** `GET /api/v1/info` gives 200, `/` and `/live` give no 401 or 403, `GET /api/v1/session`, `GET` and `PATCH /api/v1/settings/app`, `GET /api/v1/history/sessions`, `POST /api/v1/session/action` and the WebSocket upgrade give 401 with `error.code` `unauthorized`, and the session keeps running

#### Scenario: Route roles follow the API document
- **WHEN** the test reads the route table and the pairing routes of `17` §4.8 (`crates/oosst-station/src/access.rs`)
- **THEN** each pairing route has the class of the document (`owner` or `public`), the table has no duplicate route, an unknown route has no class, and an unknown command is allowed for the owner only

#### Scenario: The route table matches the station
- **WHEN** the test reads `17` §4.10, the permission table and the router (`crates/oosst-station/src/api_route_tests.rs`)
- **THEN** the three have the same methods and paths, the classes of the document and of the permission table are the same, no planned route exists, and each full route that `17` names is in the route table or in the list of planned routes
