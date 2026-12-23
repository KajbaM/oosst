## MODIFIED Requirements

### Requirement: NFR-PERF-006 Station start time
The station SHALL be ready within 5 s of its start, excluding slow camera firmware initialisation. Ready means that the UI answers, and that the camera and the microphone of a camera session started at once are connected.

Priority: S (Should) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station binary starts with `--simulate testdata/scenarios/basic_ap10.json`, and a camera session starts as soon as `GET /` answers (`crates/oosst-station/tests/startup.rs`)
- **THEN** `GET /` answers 200, and `GET /api/v1/diagnostics` shows the camera link and the audio link as `connected` at most 5 s after the start
