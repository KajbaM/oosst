# Tasks

## 1. Tests first (FR-DATA-005)

- [x] 1.1 In `crates/oosst-station/tests/session_archive.rs`, wait 2.5 s after the Replace import, then read the session. Verify: the test fails before 2.1 ("Renamed" ≠ "Archive").
- [x] 1.2 Add `fr_data_005_replace_of_the_active_session_is_refused`: start a session, export it, import the file with `on_conflict=replace`. Verify: 409 `invalid_state`, and the session still runs.
- [x] 1.3 Add `web/src/SessionImport.test.ts`: a 409 `conflict` answer gives the two sessions; a 409 `invalid_state` answer and a text answer give no conflict. Verify: `npm --prefix web test`.

## 2. Implementation

- [x] 2.1 Add `StoredJob::Import` and route the import through `sessions_api::run_stored_job`. Verify: test 1.1 passes the Replace step.
- [x] 2.2 Refuse a Replace of the created, running or paused session with `archive::ACTIVE`; `archive_api` maps it to 409 `invalid_state`. Verify: test 1.2.
- [x] 2.3 Skip the periodic save of an ended or recovered session that did not change (`Actor::periodic_save_due`), also before a stored job. Add `updated_utc` to `LIBRARY_ONLY`. Verify: test 1.1 passes.
- [x] 2.4 Open the conflict prompt only for the code `conflict` (`conflictDetails`). Verify: test 1.3.

## 3. Docs and checks

- [x] 3.1 Update `docs/design/16` §7, `docs/design/17` (import route) and `CHANGELOG.md` (Unreleased, Fixed).
- [x] 3.2 Run `cargo test -p oosst-station`, `cargo clippy` on Linux and for `x86_64-pc-windows-gnu`, `npm --prefix web test`, and `openspec validate --all --strict`.

- Check (2026-12-04, Linux): `cargo test -p oosst-station` passed (all test binaries), clippy passed on Linux and for `x86_64-pc-windows-gnu`, `npm --prefix web test` passed (297 tests), `npm --prefix web run e2e -- sessionExport.spec.ts` passed (3 tests), and `openspec validate --all --strict` passed.

## Workflow follow-up

- Archive this change with `/opsx:archive` after the merge.
