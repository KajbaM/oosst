## MODIFIED Requirements

### Requirement: NFR-SEC-006 Physiological data (future) is excluded from exports unless the user…
Exports SHALL leave out the streams of physiology kinds (heart rate, RR, ECG, respiration) unless the user opts in. The `.oosst` export SHALL include them only with `include_physiology=true`.

Priority: S (Should) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a stored session has an `aim.v1` stream and an `hr.bpm.v1` stream, and the station exports it as `.oosst` with and without `include_physiology=true` (`crates/oosst-station/tests/session_archive.rs`)
- **THEN** the plain file has the `aim.v1` stream and no `hr.bpm.v1` stream, and the opted-in file has the `hr.bpm.v1` stream

#### Scenario: Physiology kinds
- **WHEN** the core lists the stream kinds with the `physiology` tag (`crates/oosst-core/src/stream/tests.rs`)
- **THEN** `hr.bpm.v1` and `resp.v1` are physiology kinds and `aim.v1` is not
