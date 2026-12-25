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

#### Scenario: A range of live samples
- **WHEN** a client asks for `GET /api/v1/live/aim` with the epoch and the sequence numbers that it received over the WebSocket (`crates/oosst-station/tests/data_ranges.rs`, `crates/oosst-station/src/hub_tests.rs`)
- **THEN** the answer has the same samples in batches of one episode with consecutive numbers, and another epoch or a start before the buffer gets 410 with `error.code` `gone`

#### Scenario: A range of stored samples
- **WHEN** a client asks for `GET /api/v1/sessions/{id}/aim` with a time range (`crates/oosst-station/src/history/tests_ranges.rs`)
- **THEN** the answer has each stored record of the range in time order, a trace break is a record without a position, and an unknown session gets 404 with `error.code` `not_found`

#### Scenario: Statistics of a part of a session
- **WHEN** a client asks for `GET /api/v1/sessions/{id}/stats` with the scope `session`, `series:<n>` or `phase:<id>` and a list of shot kinds (`crates/oosst-station/src/history/tests_ranges.rs`)
- **THEN** the statistics of the core cover only the shots of this part and of these kinds, without excluded shots and calibration shots, and an unknown series or phase gets 404 with `error.code` `not_found`

#### Scenario: Each error has the JSON error body
- **WHEN** a client reads or deletes an item that does not exist on each route with an id, sends a wrong method, asks for an unknown path under `/api/`, or sends a session command that the session refuses (`crates/oosst-station/src/api_route_tests.rs`)
- **THEN** each error answer has `error.code` and a text in `error.message`: 404 `not_found`, 405 `method_not_allowed` and 409 `invalid_state`

#### Scenario: Text filter of the session list
- **WHEN** the library has the sessions "100% dry" and "100 dry", and a client asks for `GET /api/v1/sessions?q=` with the text `0%` (`crates/oosst-station/src/history/tests_reads.rs`)
- **THEN** the answer has only the session "100% dry", because `%`, `_` and `\` in the filter stand for themselves
