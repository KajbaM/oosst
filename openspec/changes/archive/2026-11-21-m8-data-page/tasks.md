# Tasks

## 1. Specification

- [x] 1.1 Move FR-SET-009 from the umbrella; add docs/16 §8, docs/17 and docs/13 §7.4 notes. Verify: `openspec validate --all --strict` passes.

## 2. Station

- [x] 2.1 Write the Rust tests first: `fr_set_009_*` for backup now, pruning of automatic backups, restore with a safety backup, refusal during a session and delete all sessions. Verify: the tests fail before 2.2.
- [x] 2.2 Add the backups module, the writer ops, the daily task, the data API and the access rows (design decisions 1 to 6). Verify: the tests of 2.1 pass.

## 3. Web

- [x] 3.1 Add `DataSettings.tsx` with i18n. Verify: the web tests pass.
- [x] 3.2 Write the Playwright test `FR-SET-009 data page shows backups, backs up, restores and deletes after confirmation`. Verify: it passes.

## 4. Integration

- [x] 4.1 Run `cargo xtask ci`, `npm --prefix web test`, `npm --prefix web run e2e` and `openspec validate --all --strict`. Verify: all pass.

## Workflow follow-up

- Archive this change with `/opsx:archive` after review.
