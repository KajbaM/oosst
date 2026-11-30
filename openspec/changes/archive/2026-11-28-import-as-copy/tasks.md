# Tasks

## 1. Station tests first (FR-DATA-005)

- [x] 1.1 In `crates/oosst-station/tests/session_archive.rs`, add `fr_data_005_import_as_copy`: export a session, change it (annotation), import the file with `on_conflict=copy`. Check the answer `copied` with a new id, the stored session unchanged, the copy with the same shot count, traces, metrics, annotations and attachments, and the `import_copy` audit entry. Verify: the test fails before 2.2.
- [x] 1.2 Add `fr_data_005_copy_shares_no_ids`: after a copy, no text or JSON column of a row of the new session contains an id of the source session. Verify: the test fails before 2.2.
- [x] 1.3 Add `fr_data_005_invalid_conflict_choice`: `on_conflict=merge` gives 400 `invalid_args` and no change. Verify: the test passes now and after 2.2.
- [x] 1.4 Add a unit test in `history/archive.rs`: every column of the session tables that ends in `_id` is in `ID_COLUMNS` or in the library reference list. Verify: the test fails before 2.1.

## 2. Station implementation

- [x] 2.1 Add `ID_COLUMNS` and the library reference list to `history/archive.rs`. Verify: test 1.4 passes.
- [x] 2.2 Add the conflict choice `Copy` to `ImportQuery`, `Op::Import` and `import_attached`: fill `temp.id_map`, insert with mapped columns, map `session_id` in `audit_entry.payload_json`, add the `import_copy` audit entry, answer `{"status": "copied", "id"}`. Verify: `cargo test -p oosst-station --test session_archive`.
- [x] 2.3 Add a copy of a version-1 session (rows in `aim_sample`) to the tests. Verify: the copy has the samples under the new session id.

## 3. Web client

- [x] 3.1 Extend `web/e2e/sessionExport.spec.ts` `FR-DATA-005 …`: the conflict dialog has "Copy"; Copy sends `on_conflict=copy` and shows the imported message. Verify: the test fails before 3.2.
- [x] 3.2 Add the "Copy" button and the `sessionImport.copy` and `sessionImport.copied` strings to `SessionImport.tsx` and `i18n.ts`; select the new session after a copy. Verify: `npm --prefix web test` and `npm --prefix web run e2e -- sessionExport.spec.ts` pass.

## 4. Docs

- [x] 4.1 Update `16` §7 (Replace, Copy, Cancel; the id map; the audit entry), `17` (the import route: `on_conflict` = `replace` | `copy`, the answer `copied`), `13` (the History import text) and `21` Q-DATA-12 (status Closed). Verify: `grep -n "Replace or Cancel\|Replace\" or \"Cancel" oosst-spec/docs/1[367]*` is empty.

## 5. Gates

- [x] 5.1 Run `cargo xtask ci`, `npm --prefix web test` and `openspec validate --all --strict`. Verify: all pass.

## Workflow follow-up

- Tick task 3.3 of `close-open-questions` when this change is archived.
