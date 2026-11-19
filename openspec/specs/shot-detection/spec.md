# Shot Detection Specification

## Purpose
Requirements for shot detection. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: FR-SHOT-001 Onset detection
The system SHALL satisfy this requirement: Onset detection: high-pass, envelope, adaptive noise floor, threshold.

Priority: M (Must) · Milestone: M3 · Ref: 09 §3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-SHOT-002 Sample-accurate onset refinement and the session-clock onset time
The system SHALL satisfy this requirement: Sample-accurate onset refinement and the session-clock onset time.

Priority: M (Must) · Milestone: M3 · Ref: 09 §3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-SHOT-003 Candidate feature extraction
The system SHALL satisfy this requirement: Candidate feature extraction.

Priority: M (Must) · Milestone: M3 · Ref: 09 §4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-SHOT-004 Gates G1–G7, configurable per fire mode, with the first failing…
The system SHALL satisfy this requirement: Gates G1–G7, configurable per fire mode, with the first failing reason recorded.

Priority: M (Must) · Milestone: M3/M4 · Ref: 09 §5 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Fire mode comes from the session
- **WHEN** the user starts a session with fire mode dry
- **THEN** the session stores fire_mode dry and the gates use the dry-fire switches and fingerprint

### Requirement: FR-SHOT-006 Decision timing within NFR-LAT-004
The system SHALL satisfy this requirement: Decision timing within NFR-LAT-004. Emit `shot.created` and `shot.updated`.

Priority: M (Must) · Milestone: M4 · Ref: 09 §5.2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-SHOT-007 Shot time = onset + A/V offset + per-fire-mode delay
The system SHALL satisfy this requirement: Shot time = onset + A/V offset + per-fire-mode delay.

Priority: M (Must) · Milestone: M3 · Ref: 09 §6.1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-SHOT-008 Shot position by interpolation of raw detections at the shot time
The system SHALL satisfy this requirement: Shot position by interpolation of raw detections at the shot time. `pos_approx` and `unscored` handling.

Priority: M (Must) · Milestone: M4 · Ref: 09 §7 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Interpolation record is persisted
- **WHEN** the station stores a shot
- **THEN** the shot row stores the bracketing frame seqs, the interpolation weight, pos_approx and timing_approx

### Requirement: FR-SHOT-009 Store audio snippets of candidates (configurable)
The system SHALL satisfy this requirement: Store audio snippets of candidates (configurable).

Priority: S (Should) · Milestone: M4 · Ref: 09 §8 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-SHOT-013 Live audio meter
The system SHALL satisfy this requirement: Live audio meter: noise floor, threshold, peak-hold, candidate markers.

Priority: M (Must) · Milestone: M6 · Ref: 09 §9 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Scrolling envelope plot
- **WHEN** the Microphone page is open
- **THEN** the meter shows a 5 s scrolling envelope with the noise floor, the threshold, peak-hold and candidate markers

### Requirement: FR-SHOT-005 "Learn my shot" fingerprint training and similarity scoring
The system SHALL satisfy this requirement: "Learn my shot" fingerprint training and similarity scoring.

Priority: S (Should) · Milestone: M7 · Ref: 09 §5.1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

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
The system SHALL satisfy this requirement: Sound event log with decisions, reasons and a waveform.

Priority: M (Must) · Milestone: M7 · Ref: 09 §5.3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Decision with reason and features
- **WHEN** the station decides a sound candidate during a session
- **THEN** the `sound` message has the decision, the reason code of docs/09 §5.3, the level, the similarity and the envelope of 250 ms before to 250 ms after the onset

#### Scenario: E2E-14 neighbour shots and handling noise
- **WHEN** a simulator session has own shots, a quieter neighbour shot and handling noise
- **THEN** only the own shots become shots, and the log shows each neighbour shot and each handling noise as rejected with its reason code of docs/09 §5.3, for example `relative_level` or `not_aiming`

### Requirement: FR-SHOT-011 Promote a rejected event to a shot
The system SHALL satisfy this requirement: Promote a rejected event to a shot; reject an accepted shot. Audit entries.

Priority: M (Must) · Milestone: M7 · Ref: 09 §5.3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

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
The system SHALL satisfy this requirement: What-if re-evaluation of recent events with modified thresholds.

Priority: S (Should) · Milestone: M7 · Ref: 09 §5.3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: What-if with a changed relative margin
- **WHEN** the user sets `audio.rel_margin_db` to a new value in the what-if panel
- **THEN** the panel shows the old and the new decision of each recent event of the session, from the core gate function, and the settings do not change

#### Scenario: Apply the tested values
- **WHEN** the user presses Apply after a what-if
- **THEN** the station stores the tested values through the settings API, and later decisions use them

#### Scenario: Limit of the re-evaluation
- **WHEN** a lower trigger level would detect a sound that was never a candidate
- **THEN** the what-if does not show it, and the panel states that only detected candidates are re-evaluated
