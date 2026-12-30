## MODIFIED Requirements

### Requirement: FR-SIM-002 Ground-truth export for tests
The station SHALL give the ground truth of the running scenario as an `oosst.sim.truth.v1` document at `GET /api/v1/simulator/truth`, with the planned shots, the sounds, the events, the A/V offset, the session origin and, on request, the sampled aim path.

Priority: M (Must) · Milestone: M4 · Ref: 19 §4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a test reads `GET /api/v1/simulator/truth` of the `basic_ap10.json` scenario
- **THEN** the document has `schema` `oosst.sim.truth.v1`, one entry in `shots` for each planned shot with `number`, `t_us`, `onset_us`, `x_mm`, `y_mm` and `score_tenths`, one entry in `sounds` for each own shot, neighbour shot and handling noise, the scenario `events`, `av_offset_us` and `session_origin_us`

#### Scenario: Sampled path on request
- **WHEN** the request has `step_ms` of 1 or more
- **THEN** the document also has `path` with one aim sample for each step from `from_ms` to `to_ms`, and a `step_ms` below 1 gives 400

#### Scenario: Times out of range
- **WHEN** a request has a `from_ms`, a `to_ms` or a `step_ms` that is not in the 32-bit range (about 24 days) (`crates/oosst-station/tests/simulator_pipeline.rs`)
- **THEN** the station answers 400 `invalid_args`, and the connection stays open

#### Scenario: Recorded shots match the ground truth
- **WHEN** a camera session runs on the simulated devices and the test compares each recorded shot with the planned shot of the ground truth
- **THEN** the session has one shot for each planned shot, each shot time is within 0.5 ms, each position is within 0.05 mm and each score is within 0.1 ring of the ground truth

#### Scenario: No ground truth without simulated devices
- **WHEN** the station runs with native devices and a client reads `GET /api/v1/simulator/truth`
- **THEN** the station answers 404
