# Tasks

## 1. Specification

- [x] 1.1 Replace the placeholder scenarios of FR-DATA-004 and FR-REP-007 in the umbrella delta specs with concrete scenarios. Verify: `openspec validate --all --strict` passes.
- [x] 1.2 Add the implementation notes to docs/13 §6.3 and docs/16 §7. Verify: the docs agree with the design.

## 2. Core and WASM

- [x] 2.1 Write the Rust tests first: `fr_data_004_*` for the CSV quoting, the columns, the score format, the trace flags and the summary schema. Verify: the tests fail before 2.2.
- [x] 2.2 Add `oosst_core::export` and the WASM exports `shots_csv_json`, `trace_csv_json` and `summary_json` (design decisions 1 to 4). Verify: the tests of 2.1 pass.

## 3. Web

- [x] 3.1 Write the Vitest test of the export module (input mapping, file names, SVG shots). Verify: the test fails before 3.2.
- [x] 3.2 Add the export module, the target SVG writer, the Export menu and the i18n strings (design decisions 5 and 6). Verify: the test of 3.1 and the existing web tests pass.
- [x] 3.3 Write the Playwright test `FR-DATA-004 FR-REP-007 History exports the shots CSV, the summary and the target SVG`. Verify: it passes.

## 4. Integration

- [x] 4.1 Run `cargo xtask ci`, `npm --prefix web test`, `npm --prefix web run e2e` and `openspec validate --all --strict`. Verify: all pass.

## Workflow follow-up

- Archive this change with `/opsx:archive` after review.
