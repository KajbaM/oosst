## MODIFIED Requirements

### Requirement: FR-DATA-007 Recompute job for derived data, with a version stamp
The station SHALL re-derive the scores, counted values, totals and shot metrics of an ended stored session from its stored inputs with `POST /api/v1/sessions/{id}/recompute`, and SHALL stamp the result with the core version in `computed_with`.

Priority: M (Must) · Milestone: M6 · Ref: 16 §6 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a client starts the recompute job for an ended session with a stored score that the current core computes differently
- **THEN** the answer lists the changed shot numbers and has `computed_with` equal to the core version, the shot, the totals and the `shot_metric` rows have the new values, an `audit_entry` row with the action `rescore` is added, and a second run changes nothing

#### Scenario: Recompute refused
- **WHEN** a client starts the recompute job for an active session, for an unknown session, or with a control time outside its range
- **THEN** the station answers 409, 404 or 400, and the library does not change

#### Scenario: Recompute follows the calibration timeline
- **WHEN** the recompute job runs on a session with two calibration versions
- **THEN** each aim sample and shot is recomputed from raw detections with the version in force at its time, and the results carry the core version stamp

#### Scenario: Corrected miss outside its window
- **WHEN** a correction in History moves a miss outside its series window onto the target
- **THEN** the shot gets its new score, and it counts 0 with the stored policy `zero` and its score with the policy `flag`
