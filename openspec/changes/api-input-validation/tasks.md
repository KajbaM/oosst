# Tasks

## 1. Station

- [x] 1.1 Write the test over each write route of the router (`nfr_sec_003_each_write_route_refuses_an_invalid_body`) and the test of the path and query values. Verify: before the fix, a probe with the same bodies shows the routes that accept them.
  - Result (2026-12-22): the probe found the defects of the proposal.
- [x] 1.2 Refuse a body that is not a JSON object, refuse unknown fields in the two routes, and give each plain text 400 and 415 the JSON error body. Verify: the tests of 1.1 pass.

## 2. Web client

- [x] 2.1 Show the message of the error body for each refused request, and keep the problem list of the preset, target and settings imports. Verify: `npm --prefix web test` passes.

## 3. Close

- [x] 3.1 Update docs/17 §4 and `openspec/GAPS.md`. Run `cargo xtask ci`, `cargo xtask web`, the e2e suite and the Windows clippy. Verify: all pass, except the flakes that `openspec/GAPS.md` lists.
  - Result (2026-12-22): `cargo xtask ci`, 425 web tests, the types, the lint and the Windows clippy pass. e2e: 235 tests pass and 1 fails (`FR-CAP-005 opens dynamic camera settings`). It needs the camera of the development host, and it also fails on the base commit (`openspec/GAPS.md`, "Flaky tests").
