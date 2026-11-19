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
