## 1. Body limit

- [x] 1.1 Write the test first: a body of `API_BODY_LIMIT` + 1 bytes to `POST /api/v1/presets` and `POST /api/v1/presets/import` gets 413 `too_large` and changes no preset; a small invalid body still gets 400; the session file import reads a larger body. Then add the explicit limit and the JSON body of the 413 answer. Verify: `cargo test -p oosst-station --bin oosst-station nfr_sec_003`, and the test fails with a limit of 4 MiB.
- [x] 1.2 Update docs/17 §4 and NFR-SEC-003. Verify: `cargo xtask links` and `openspec validate --all --strict`.
- [x] 1.3 Run `cargo xtask ci`, `cargo xtask web`, the full e2e suite and the Windows clippy. Verify: all pass, except the flakes that `openspec/GAPS.md` lists.
  - Result (2026-12-11): `cargo xtask ci`, `cargo xtask web` and the Windows clippy passed. The e2e suite: 176 passed, 2 skipped (the docs screenshots, and `live.spec.ts:820` with a saved scale calibration).
- [x] 1.4 After the merge, dismiss the 13 `rust/unsafe-deserialization` alerts as "false positive" with a link to this change, and the 4 `rust/cleartext-logging` alerts in `crates/oosst-station/tests/` as "used in tests" (a session id is not a secret). Verify: code scanning shows 0 open alerts.
  - Result (2026-12-11): the 17 alerts are dismissed, #9 to #21 as "false positive" and #5 to #8 as "used in tests". Code scanning shows 0 open alerts.

## 2. Unknown fields

- [x] 2.1 Write the test first: each request body type of the station API refuses an unknown field, and the recompute request also refuses one in `params`. Then add `deny_unknown_fields` to the 15 types that did not have it, and answer the 422 rejection of the JSON extractor as 400 `invalid_args` with the JSON error body. Do not change `AudioConfig` and `CameraModeSetting`: the UI sends back objects that the station sent, and the equipment profile stores `CameraModeSetting`. Verify: `cargo test -p oosst-station --bin oosst-station nfr_sec_003` fails before the change and passes after it.
- [x] 2.2 Run `cargo xtask ci`, `cargo xtask web`, the full e2e suite and the Windows clippy. Verify: all pass, except the flakes that `openspec/GAPS.md` lists.
  - Result (2026-12-11): `cargo xtask ci`, `cargo xtask web` and the Windows clippy passed. The e2e suite with parallel workers on a loaded host: 167 passed, 3 failed in `wizard.spec.ts` (orientation, image quality, NFR-LAT-002). Again with 1 worker: 170 passed, 2 skipped.
