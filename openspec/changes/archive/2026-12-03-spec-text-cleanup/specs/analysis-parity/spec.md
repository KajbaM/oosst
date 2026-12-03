## MODIFIED Requirements

### Requirement: FR-PAR-019 Station lane name and number
The station SHALL have a lane name (`station.lane_name`, default the host name) and a lane number (`station.lane_number`). Every client SHALL show them in the top bar. Each session SHALL store the values that were set at its start.

Priority: S (Should) · Milestone: M7 · Ref: 14 §7 · Origin: `docs/design/03-analysis-feature-set.md`

#### Scenario: Lane in the UI
- **WHEN** `station.lane_name` is "Lane A" and `station.lane_number` is 3
- **THEN** the top bar of every client shows "Lane A · 3", and `welcome.data.station` has the name and the number

#### Scenario: Default lane name
- **WHEN** `station.lane_name` is null
- **THEN** the station uses the host name as the lane name

#### Scenario: Lane stored with the session
- **WHEN** a session starts
- **THEN** the session stores the lane name and number of that time, and History shows them for the session after a later lane change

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

## RENAMED Requirements

- FROM: `### Requirement: FR-PAR-012 Warn when a correction moves shots by more than the ring-8 scoring…`
- TO: `### Requirement: FR-PAR-012 Large-correction warning`

- FROM: `### Requirement: FR-PAR-019 Station lane / firing-point name and number, shown in the UI and…`
- TO: `### Requirement: FR-PAR-019 Station lane name and number`

- FROM: `### Requirement: FR-PAR-010 Target print option "plain black disc" (no ring lines or numbers…`
- TO: `### Requirement: FR-PAR-010 Plain black disc style of the target print`

- FROM: `### Requirement: FR-PAR-007 Session info panel with all fields of 11 §4 (session info…`
- TO: `### Requirement: FR-PAR-007 Session info panel with a selectable scope`
