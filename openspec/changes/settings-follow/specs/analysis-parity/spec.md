## MODIFIED Requirements

### Requirement: FR-PAR-009 "Ultra-sensitive" audio preset for very quiet dry-fire clicks
The audio settings SHALL have the preset `ultra_sensitive` for very quiet dry-fire clicks. The preset SHALL lower the detection thresholds and SHALL force on the gates G4 (aiming context) and G6 (fingerprint). A change of one of its values SHALL set the preset to `custom`.

Priority: S (Should) · Milestone: M7 · Ref: 09 §5 · Origin: `docs/design/03-analysis-feature-set.md`

#### Scenario: Preset bundle
- **WHEN** the user selects the audio preset `ultra_sensitive`
- **THEN** `abs_threshold_db` is −50, `snr_margin_db` is 12, `max_rise_ms` is 5, and G4 and G6 are forced on

#### Scenario: Quiet clicks are detected
- **WHEN** dry-fire clicks at −45 dBFS come with the `ultra_sensitive` preset while the shooter aims
- **THEN** each click is an accepted shot, and with the `standard` preset no click is a candidate

#### Scenario: Edit switches to custom
- **WHEN** the user changes one value of the bundle
- **THEN** the preset becomes `custom`

#### Scenario: Threshold or refractory time of the Sound page
- **WHEN** the preset is `standard` and the user moves the threshold or changes the refractory time on the Sound page (`crates/oosst-station/tests/settings_sources.rs`)
- **THEN** the preset becomes `custom`, so the user can select `standard` again to get its values back, and a request with the same values keeps the preset
