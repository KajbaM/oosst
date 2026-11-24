## MODIFIED Requirements

### Requirement: NFR-SEC-003 All API inputs are validated (schemas)
The station SHALL validate each API input and refuse an invalid input with 400 `invalid_args` and no change. An API input SHALL not name a file path on the station. Each answer SHALL have a strict Content-Security-Policy: `default-src 'self'`, `object-src 'none'`, `frame-ancestors 'none'` and no `'unsafe-eval'`.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station answers a request, and the browser opens the Live, Coach, Settings, History, Tools and Diagnostics views and the help (`crates/oosst-station/src/security.rs`, `web/e2e/csp.spec.ts`)
- **THEN** the policy starts with `default-src 'self';`, has `object-src 'none'` and `frame-ancestors 'none'`, has no `'unsafe-eval'` and no `script-src 'self' 'unsafe-inline'`, the answer has `X-Content-Type-Options: nosniff`, the WASM core loads, and no view causes a policy violation

#### Scenario: Invalid input is refused without a change
- **WHEN** a client sends an invalid shooter, a settings patch with `kf.q` 0.0, a preset import with an unknown field, or a settings file with a bad setting and a bad preset (`crates/oosst-station/tests/shooters_api.rs`, `crates/oosst-station/src/app_settings.rs`, `crates/oosst-station/src/presets_api_tests.rs`, `crates/oosst-station/tests/settings_transfer.rs`)
- **THEN** each request gets 400 `invalid_args` with the refused field or every problem in `details`, the patch error names "minimum", and the stored settings, presets and shooters do not change

#### Scenario: No file path from the client
- **WHEN** a client imports a `.oosst` file, or asks to restore the backup `../oosst.db` (`crates/oosst-station/tests/session_archive.rs`, `crates/oosst-station/tests/data_page.rs`)
- **THEN** `POST /api/v1/history/import` takes the file bytes in the request body, and the restore of `../oosst.db` gives 404
