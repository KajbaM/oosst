## ADDED Requirements

### Requirement: FR-PAR-009 "Ultra-sensitive" audio preset for very quiet dry-fire clicks
The system SHALL satisfy this requirement: **"Ultra-sensitive" audio preset** for very quiet dry-fire clicks: lower thresholds; relies on the G4 aiming context and the fingerprint.

Priority: S (Should) · Milestone: M7 · Ref: 09 §5 · Origin: `oosst-spec/docs/03-scatt-feature-parity.md`

#### Scenario: Preset bundle
- **WHEN** the user selects the audio preset `ultra_sensitive`
- **THEN** `abs_threshold_db` is −50, `snr_margin_db` is 12, `max_rise_ms` is 5, and G4 and G6 are forced on

#### Scenario: Quiet clicks are detected
- **WHEN** dry-fire clicks at −45 dBFS come with the `ultra_sensitive` preset while the shooter aims
- **THEN** each click is an accepted shot, and with the `standard` preset no click is a candidate

#### Scenario: Edit switches to custom
- **WHEN** the user changes one value of the bundle
- **THEN** the preset becomes `custom`
