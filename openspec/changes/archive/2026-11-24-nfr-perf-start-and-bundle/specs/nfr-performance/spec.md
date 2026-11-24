## MODIFIED Requirements

### Requirement: NFR-PERF-006 Station start to "ready" (UI reachable, devices opened) ≤ 5 s,…
The station SHALL be ready within 5 s of its start, excluding slow camera firmware initialisation. Ready means that the UI answers, the microphone runs, and the camera of a camera session started at once is connected.

Priority: S (Should) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station binary starts with `--simulate testdata/scenarios/basic_ap10.json`, and a camera session starts as soon as `GET /` answers (`crates/oosst-station/tests/startup.rs`)
- **THEN** `GET /` answers 200, and `GET /api/v1/diagnostics` shows the camera link and the audio link as `connected` at most 5 s after the start

### Requirement: NFR-PERF-008 WASM core bundle ≤ 1.5 MB (gzip)
The WASM core bundle SHALL be at most 1.5 MB with gzip. The UI SHALL load in 2 s or less from the station on localhost.

Priority: S (Should) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** `web/src/bundleSize.test.ts` compresses `web/pkg/oosst_wasm_bg.wasm` with gzip
- **THEN** the compressed size is at most 1 572 864 bytes

#### Scenario: UI load time
- **WHEN** a browser opens `/` of the local station (`web/e2e/performance.spec.ts`)
- **THEN** the tabs of the main view show at most 2000 ms after the start of the navigation
