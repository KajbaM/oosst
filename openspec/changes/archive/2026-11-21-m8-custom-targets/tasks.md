# Tasks

## 1. Specification

- [x] 1.1 Add the table to docs/16 §4 (migration note) and the routes to docs/17 §4.3. Verify: the docs agree with the design.

## 2. Station

- [x] 2.1 Write the Rust tests first: `fr_sco_008_*` for create, refused document, patch, read-only built-in, delete in use, export and import, and a session on a custom target. Verify: the tests fail before 2.2.
- [x] 2.2 Add the migration, the rows, the registry, the API, the access rows and the `target_data` change (design decisions 1 to 6). Verify: the tests of 2.1 and the existing tests pass.
- [x] 2.3 Add `validate_target_json` to WASM. Verify: a Vitest test checks a valid and a refused document.

## 3. Integration

- [x] 3.1 Run `cargo xtask ci`, `npm --prefix web test`, `npm --prefix web run e2e` and `openspec validate --all --strict`. Verify: all pass.

## Workflow follow-up

- Archive this change with `/opsx:archive` after review.
