## MODIFIED Requirements

### Requirement: FR-SHOT-005 "Learn my shot" fingerprint training and similarity scoring
"Learn my shot" SHALL train a fingerprint from 5 to 10 accepted shots of one fire mode, per equipment profile. When a fingerprint exists, each sound event SHALL get a similarity in (0, 1], and the gate G6 SHALL use the fingerprint of the current profile.

Priority: S (Should) · Milestone: M7 · Ref: 09 §5.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Training from accepted shots
- **WHEN** the user runs "Learn my shot" with 5 to 10 accepted shots of one fire mode
- **THEN** the station stores a template of per-feature mean and standard deviation for that fire mode

#### Scenario: Fingerprint per equipment profile
- **WHEN** the user trains a fingerprint with equipment profile A, then selects profile B
- **THEN** profile B has no fingerprint for that fire mode, and G6 uses the fingerprint of the current profile only

#### Scenario: Similarity on every event
- **WHEN** a fingerprint exists and a sound event is decided
- **THEN** the event has a similarity in (0, 1], and the event log shows it

### Requirement: FR-SHOT-010 Sound event log with decisions, reasons and a waveform
The station SHALL log each decided sound candidate of a session with its decision, its reason code (docs/09 §5.3), its level, its similarity and its envelope from 250 ms before to 250 ms after the onset.

Priority: M (Must) · Milestone: M7 · Ref: 09 §5.3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Decision with reason and features
- **WHEN** the station decides a sound candidate during a session
- **THEN** the `sound` message has the decision, the reason code of docs/09 §5.3, the level, the similarity and the envelope of 250 ms before to 250 ms after the onset

#### Scenario: E2E-14 neighbour shots and handling noise
- **WHEN** a simulator session has own shots, a quieter neighbour shot and handling noise
- **THEN** only the own shots become shots, and the log shows each neighbour shot and each handling noise as rejected with its reason code of docs/09 §5.3, for example `relative_level` or `not_aiming`

### Requirement: FR-SHOT-011 Promote a rejected event to a shot
A client SHALL promote a rejected sound event to a shot, and SHALL reject an accepted shot. Each action SHALL write an audit entry. A restore SHALL never make a second shot.

Priority: M (Must) · Milestone: M7 · Ref: 09 §5.3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Promote
- **WHEN** a client runs `shot.promote` with the id of a rejected sound event
- **THEN** the engine creates a shot at the event time and aim, the shot has source `promoted`, and the audit log has a `promote` entry

#### Scenario: Reject an accepted shot
- **WHEN** a client rejects the shot of an accepted sound event
- **THEN** the shot is soft-deleted with an audit entry, and the sound event gets decision `rejected` with reason `manual_reject`

#### Scenario: Restore a rejected shot
- **WHEN** a client restores the shot of a `manual_reject` event, or promotes that event
- **THEN** the shot is valid again, no second shot exists, and the sound event gets decision `accepted` without a reason

### Requirement: FR-SHOT-012 What-if re-evaluation of recent events with modified thresholds
The what-if panel SHALL re-evaluate the detected candidates of the recent sound events with changed thresholds through the core gate function, and SHALL show the old and the new decisions. The settings SHALL change only when the user presses Apply.

Priority: S (Should) · Milestone: M7 · Ref: 09 §5.3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: What-if with a changed relative margin
- **WHEN** the user sets `audio.rel_margin_db` to a new value in the what-if panel
- **THEN** the panel shows the old and the new decision of each recent event of the session, from the core gate function, and the settings do not change

#### Scenario: Apply the tested values
- **WHEN** the user presses Apply after a what-if
- **THEN** the station stores the tested values through the settings API, and later decisions use them

#### Scenario: Limit of the re-evaluation
- **WHEN** a lower trigger level would detect a sound that was never a candidate
- **THEN** the what-if does not show it, and the panel states that only detected candidates are re-evaluated

## RENAMED Requirements

- FROM: `### Requirement: FR-SHOT-004 Gates G1–G7, configurable per fire mode, with the first failing…`
- TO: `### Requirement: FR-SHOT-004 Gates G1–G7 per fire mode`
