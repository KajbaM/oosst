# Proposal

## Why

A shooter backs up a session or gives it to a coach as one file, and the coach opens it on another station (docs/16 §7, FR-DATA-004 `.oosst`, FR-DATA-005, FR-REP-007). The station has no session file: History exports CSV, JSON and images only, and nothing imports a session.

## What Changes

- `GET /api/v1/history/sessions/{id}/export.oosst`: a SQLite file with the library schema (same `application_id` and `user_version`) and exactly one session with its rows (shots, metrics, phases, series, episodes, sound events, pauses, audit entries, annotations, attachments, streams and chunks) and its dependencies: the shooter, the equipment profile, the calibration profile with its versions and events, and the custom target of the session.
- `POST /api/v1/history/import[?on_conflict=replace]` with the file as the body. The station checks the file (application id, schema version, exactly one session), migrates a copy of an older file, and imports in one transaction:
  - a new session id: the session and its rows are added; missing dependencies are added; stored dependencies with the same id stay as they are;
  - the same id with the same content: nothing changes (`"status": "identical"`);
  - the same id with other content: 409 `conflict` with the two titles and dates; with `on_conflict=replace` the stored session is replaced.
- History: the Export menu gets "Session file (.oosst)"; the library gets "Import session file" with the conflict prompt (Replace or Cancel).
- Concrete scenarios for FR-DATA-005 in a delta; FR-DATA-004 and FR-REP-007 get their `.oosst` scenarios done (the PDF part stays open).

Requirement ids: FR-DATA-005, FR-DATA-004 and FR-REP-007 (`.oosst` part).

Out of scope:
- Import as a copy with a new id. Child rows have their own ids; docs/16 does not define a renumbering. docs/21 gets Q-DATA-12 with the default (Replace or Cancel).
- Backups and the Data page (FR-SET-009).
- Browser-only analysis mode.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `data-storage`: FR-DATA-005 (ADDED, from the umbrella).

## Impact

- `crates/oosst-station/src/history/` (an archive module: export with `ATTACH`, import with checks and one transaction), routes and access rows, tests.
- `web/src/`: the Export menu entry, the import control and the conflict prompt in History, i18n, Playwright test.
- `oosst-spec/docs/16` §7, `docs/17` §4.4, `docs/21` (Q-DATA-12).
