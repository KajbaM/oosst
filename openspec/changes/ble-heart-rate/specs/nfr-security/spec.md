## MODIFIED Requirements

### Requirement: NFR-SEC-006 Physiological data only in opt-in exports
Exports SHALL leave out the streams of physiology kinds (heart rate, RR, ECG, respiration) and the metrics with the namespace `hr` or `resp` unless the user opts in. This applies to each export format. The `.oosst` export SHALL include them only with `include_physiology=true`.

Priority: S (Should) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`; metrics: `ble-heart-rate`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a stored session has an `aim.v1` stream and an `hr.bpm.v1` stream, and the station exports it as `.oosst` with and without `include_physiology=true` (`crates/oosst-station/tests/session_archive.rs`)
- **THEN** the plain file has the `aim.v1` stream and no `hr.bpm.v1` stream, and the opted-in file has the `hr.bpm.v1` stream

#### Scenario: Physiology kinds
- **WHEN** the core lists the stream kinds with the `physiology` tag (`crates/oosst-core/src/stream/tests.rs`)
- **THEN** `hr.bpm.v1`, `resp.v1` and `resp.rate.v1` are physiology kinds and `aim.v1` is not

#### Scenario: Metrics from heart data
- **WHEN** a session has shots with `hr.bpm_at_shot` 80, and the user exports it as CSV, JSON, PDF and `.oosst` without the opt-in
- **THEN** no file has the key `hr.bpm_at_shot` or its value, and the other metrics are in the files

## ADDED Requirements

### Requirement: NFR-SEC-007 Physiological data needs consent and stays private
The station SHALL record physiological data only when the shooter of the session gave consent. By default, only the role `owner` SHALL receive it. The user SHALL be able to delete the physiological data of a session and keep the shots. The log and the diagnostics bundle SHALL have no physiological value.

Priority: M (Must) · Milestone: M11 · Ref: 16 §8, 17 §2 · Origin: project owner request, 2026-12-24

#### Scenario: Shooter without consent
- **WHEN** a heart rate sensor is connected and the shooter of the session gave no consent
- **THEN** the session has no `hr.bpm.v1` stream, and the live value does not show

#### Scenario: Coach client
- **WHEN** a client with the role `coach` subscribes to `sensor.hr.bpm.v1` and the owner did not allow it
- **THEN** the client gets no message, no `withheld`, no `gap` and no channel table entry for the stream (FR-SEN-040), and `GET /api/v1/sessions/{id}/streams` does not list the stream for this client

#### Scenario: Delete the physiological data
- **WHEN** the owner deletes the physiological data of a session with 60 shots and an `hr.bpm.v1` stream
- **THEN** the session has 60 shots, no physiology stream and no metric with the namespace `hr` or `resp`, and an audit entry tells the deletion without a value
