# Tasks

## 1. Specification

- [x] 1.1 Move FR-DATA-005 from the umbrella; mark the `.oosst` scenarios of FR-DATA-004 and FR-REP-007 as done; add docs/16 §7, docs/17 §4.4 and docs/21 Q-DATA-12. Verify: `openspec validate --all --strict` passes.

## 2. Station

- [x] 2.1 Write the Rust tests first: `fr_data_005_*` for export content, import of a new session with dependencies, identical import, conflict and replace, refused files and the rollback. Verify: the tests fail before 2.2.
- [x] 2.2 Add the archive module, the routes and the access rows (design decisions 1 to 6). Verify: the tests of 2.1 pass.

## 3. Web

- [x] 3.1 Add "Session file (.oosst)" to the Export menu, "Import session file" and the conflict prompt to History, with i18n. Verify: the web tests pass.
- [x] 3.2 Write the Playwright test `FR-DATA-005 History exports a session file and imports it with the conflict prompt`. Verify: it passes.

## 4. Integration

- [x] 4.1 Run `cargo xtask ci`, `npm --prefix web test`, `npm --prefix web run e2e` and `openspec validate --all --strict`. Verify: all pass.

## Workflow follow-up

- Archive this change with `/opsx:archive` after review.
