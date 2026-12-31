# NFR Security Specification

## Purpose
Security and privacy: local access by default, no outbound connections, input validation, client tokens, dependency checks and physiology data in exports. Narrative: `docs/design/14-system-architecture.md` §9 and `docs/design/17-api-and-protocol.md`.

## Requirements

### Requirement: NFR-SEC-001 The station binds to localhost by default
The station SHALL listen as FR-NET-001 specifies: on `127.0.0.1` only while `network.lan_enabled` is false, which is the default. LAN access SHALL be opt-in. A remote client SHALL pair to get a token with the role `coach` or `viewer`, and SHALL never get the role `owner`.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station starts with the default settings
- **THEN** `network.lan_enabled` is false, and the station listens on `127.0.0.1` only

#### Scenario: LAN access needs pairing
- **WHEN** the station starts with `network.lan_enabled` true, and a remote client without a token calls the API
- **THEN** the station listens on `0.0.0.0`, refuses the API call with 401, and gives the remote client access only to the UI files and the pairing endpoints

#### Scenario: Roles of remote clients
- **WHEN** a client from a non-loopback address connects with a valid client token
- **THEN** it gets the role of its token (`coach` or `viewer`), and only a loopback client gets the role `owner`

### Requirement: NFR-SEC-002 No outbound network traffic
The product SHALL open no connection to the internet, SHALL send no telemetry and SHALL have no update check. A station SHALL open no outbound network connection. A hub (`--hub`, FR-HUB-001) SHALL connect only to stations that it found with mDNS or that the user added, on a loopback, private or link-local address.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`; hub: ADR-023

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station runs without `--hub`
- **THEN** it only answers requests on its listening socket, it opens no client connection, and the UI sends each request to a relative path of the station

#### Scenario: mDNS only when enabled
- **WHEN** `network.lan_enabled` is false or `network.mdns` is false
- **THEN** the station does not open the mDNS responder and sends no mDNS packets
- **AND** when both are true, the mDNS advertisements are the only packets that the station sends without a request

#### Scenario: Help works offline
- **WHEN** the user selects a Help link
- **THEN** the station serves the user guide from the binary at `/help/`, and the links of the guide work without a network connection

#### Scenario: Hub connects only to local stations
- **WHEN** the user adds the station address `http://203.0.113.5:8080/` on the hub
- **THEN** the hub refuses the address with `invalid_args`, opens no connection to it, and counts and logs the refusal

#### Scenario: Hub client code only in hub mode
- **WHEN** the station runs without `--hub`
- **THEN** the station starts no hub discovery and no hub connection task, and the hub client code opens no socket

### Requirement: NFR-SEC-003 All API inputs are validated (schemas)
The station SHALL validate each API input and refuse an invalid input with 400 `invalid_args` and no change. An API input SHALL not name a file path on the station. A request body above 2 MiB SHALL get 413 `too_large` before the station reads it; only the session file import has a larger limit. Each answer SHALL have a strict Content-Security-Policy (see the scenarios).

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station answers a request, and the browser opens the Live, Coach, Settings, History, Tools and Diagnostics views and the help (`crates/oosst-station/src/security.rs`, `web/e2e/csp.spec.ts`)
- **THEN** the policy starts with `default-src 'self';`, has `object-src 'none'` and `frame-ancestors 'none'`, has no `'unsafe-eval'` and no `script-src 'self' 'unsafe-inline'`, the answer has `X-Content-Type-Options: nosniff`, the WASM core loads, and no view causes a policy violation

#### Scenario: Invalid input is refused without a change
- **WHEN** a client sends an invalid shooter, a settings patch with `kf.q` 0.0, a preset import with an unknown field, a recompute or session request with an unknown field, or a settings file with a bad setting and a bad preset (`crates/oosst-station/tests/shooters_api.rs`, `crates/oosst-station/src/app_settings.rs`, `crates/oosst-station/src/presets_api_tests.rs`, `crates/oosst-station/src/main.rs`, `crates/oosst-station/tests/settings_transfer.rs`)
- **THEN** each request gets 400 `invalid_args` with the refused field or every problem in `details`, the patch error names "minimum", and the stored settings, presets and shooters do not change

#### Scenario: No file path from the client
- **WHEN** a client imports a `.oosst` file, or asks to restore the backup `../oosst.db` (`crates/oosst-station/tests/session_archive.rs`, `crates/oosst-station/tests/data_page.rs`)
- **THEN** `POST /api/v1/history/import` takes the file bytes in the request body, and the restore of `../oosst.db` gives 404

#### Scenario: A body above the limit is refused
- **WHEN** a client sends a JSON body of 2 MiB + 1 byte to the preset create and the preset import (`crates/oosst-station/src/presets_api_tests.rs`)
- **THEN** each request gets 413 with the error body of docs/17 and the code `too_large`, no preset changes, a small invalid body still gets 400 `invalid_args`, and the session file import reads a body above 2 MiB

#### Scenario: Memory of a session file import
- **WHEN** a client sends a large file to the session file import (`crates/oosst-station/src/session_upload.rs`)
- **THEN** the station writes it part by part to a folder next to the library that only its user can read (the temporary folder of the OS can be in the memory); it keeps nothing of a file without the header of a SQLite database and answers 400 `invalid_args`; a file above 1 GiB gets 413 `too_large`; the folder is gone after the import and when the client goes away, and the next start deletes the folder of an import that a power cut stopped

#### Scenario: Wrong file in an import of the page
- **WHEN** the user selects a file above 2 MiB for an import of presets, targets, settings or comparison results, a file that is not a SQLite database for the session import, or a file that the browser cannot read (`web/src/importFile.test.ts`, `web/e2e/settingsFile.spec.ts`)
- **THEN** the page tells the reason and sends no request, because Firefox and Safari show only a connection error for a refused large body

#### Scenario: A body of the wrong shape gets invalid_args
- **WHEN** a client sends a session action with an unknown field or with a number as the action name, or any request body type of the station gets an unknown field (`crates/oosst-station/src/presets_api_tests.rs`, `crates/oosst-station/src/main.rs`, `crates/oosst-station/src/sessions_api.rs`)
- **THEN** the station answers 400 with the JSON error body of docs/17 and the code `invalid_args`, the message names the unknown field, and the station does not answer 422 with plain text

#### Scenario: Each write route refuses an invalid body
- **WHEN** a client sends `[]`, `7`, `null`, text that is not JSON, or an object with only an unknown field to each `POST`, `PUT` and `PATCH` route of the router except the session file import (`crates/oosst-station/src/api_route_tests.rs`)
- **THEN** each route refuses the body with a JSON error body, a body that is not an object gets 400 `invalid_args`, and the settings, the session, the presets, the targets, the shooters and the equipment do not change; a route without a request body ignores the fields of an object

#### Scenario: Body without the JSON content type
- **WHEN** a client sends `{}` with the content type `text/plain` to each `POST`, `PUT` and `PATCH` route with a JSON body, except `POST /api/v1/pairing/complete` and `/claim` (`crates/oosst-station/src/api_route_tests.rs`)
- **THEN** each route answers 400 `invalid_args`, the message names `Content-Type`, and no stored data changes; a request without a body stays valid for the recompute of a session and the start of the calibration wizard

#### Scenario: A refused settings patch names each setting
- **WHEN** a client sends a settings patch with an unknown setting, `d1.threshold` 300, `kf.q` 0.0 and `trace.gap_break_ms` 5 (`crates/oosst-core/src/settings/tests.rs`)
- **THEN** the answer has one problem for each of the four settings with its name, also for a value that the type of the setting cannot hold, and no setting changes

#### Scenario: The schema check of a preset and a target of a client
- **WHEN** a client sends each bundled preset and each built-in target, or a preset or target with two wrong fields (`crates/oosst-core/src/session/tests_presets.rs`, `crates/oosst-core/src/targets.rs`)
- **THEN** the result is equal to the parse of the stored document, and an error names the path of each wrong field

#### Scenario: Wrong path and query values get invalid_args
- **WHEN** a client sends the text `x` for a number in the path or in the query (`crates/oosst-station/src/api_route_tests.rs`)
- **THEN** the station answers 400 with the JSON error body of docs/17 and the code `invalid_args`

#### Scenario: Attachment of an imported session
- **WHEN** a client reads an attachment with a type that the station does not write, for example `text/html` (`crates/oosst-station/src/sessions_api.rs`)
- **THEN** the answer has the type `application/octet-stream` and `Content-Disposition: attachment`, so the browser does not run it as a page of the station

#### Scenario: Large body of a pairing request
- **WHEN** a client without a token sends a body above 4 KB to `POST /api/v1/pairing/complete` or `/claim` (`crates/oosst-station/src/presets_api_tests.rs`)
- **THEN** the station answers 413 `too_large` and does not hold the body in memory

#### Scenario: Too many channels
- **WHEN** a client names 65 channels in `want` or `resume`, or subscribes to a new channel when it has 64 (`crates/oosst-station/src/ws_tests.rs`)
- **THEN** the station answers `invalid_args`

### Requirement: NFR-SEC-004 Client tokens are stored hashed and can be revoked
The station SHALL store only the SHA-256 hash of each client token, and SHALL refuse a token at once after the owner revokes the client.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a remote client pairs with the correct PIN and gets a client token
- **THEN** the `paired_client` row has `token_hash` equal to the SHA-256 of the token, and no file of the library contains the token text

#### Scenario: Revoke
- **WHEN** the owner calls `DELETE /api/v1/pairing/clients/{client_id}`
- **THEN** the station deletes the row, closes each open socket of that client with `error` `revoked`, refuses the token as bearer token, as cookie and on a WebSocket upgrade with 401, and the other paired clients keep their access

### Requirement: NFR-SEC-005 Dependency vulnerability and licence audit in CI
CI SHALL fail when a Rust crate has a known vulnerability, is yanked, or has a licence outside the `deny.toml` allow list (`cargo deny check`). CI SHALL fail when a production web package has a known vulnerability (`npm audit --omit=dev`) or a licence outside the same allow list.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the CI workflow runs on Linux (`.github/workflows/ci.yml`)
- **THEN** it runs `cargo xtask ci` (with `cargo deny check`), `cargo xtask web` (with the web licence check) and `npm audit --omit=dev --prefix web`, and a failure of one of them fails the job

#### Scenario: Web licence check
- **WHEN** the allow list of `deny.toml` has MIT, Apache-2.0 and "Apache-2.0 WITH LLVM-exception" (`xtask/src/third_party.rs`)
- **THEN** "MIT", "(MIT OR GPL-3.0)", "MIT AND Apache-2.0" and "Apache-2.0 WITH LLVM-exception" are allowed, and "GPL-3.0", "MIT AND GPL-3.0" and a package without a licence are refused

### Requirement: NFR-SEC-006 Physiological data only in opt-in exports
Exports SHALL leave out the streams of physiology kinds (heart rate, RR, ECG, respiration) unless the user opts in. The `.oosst` export SHALL include them only with `include_physiology=true`.

Priority: S (Should) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a stored session has an `aim.v1` stream and an `hr.bpm.v1` stream, and the station exports it as `.oosst` with and without `include_physiology=true` (`crates/oosst-station/tests/session_archive.rs`)
- **THEN** the plain file has the `aim.v1` stream and no `hr.bpm.v1` stream, and the opted-in file has the `hr.bpm.v1` stream

#### Scenario: Physiology kinds
- **WHEN** the core lists the stream kinds with the `physiology` tag (`crates/oosst-core/src/stream/tests.rs`)
- **THEN** `hr.bpm.v1` and `resp.v1` are physiology kinds and `aim.v1` is not
