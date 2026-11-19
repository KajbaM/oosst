# Scatt Parity Specification

## Purpose
Requirements for scatt parity. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: FR-PAR-001 Auto-replay after shot
The system SHALL satisfy this requirement: **Auto-replay after shot:** after the post-shot window plus `live.auto_replay.pause_ms` (default 1000), replay the shot's trace in the Live target at `live.auto_replay.speed_pct` (default 100 %). It can be interrupted by a new aiming episode. On by default in the Live view.

Priority: M (Must) · Milestone: M5 · Ref: 13 §5.1 · Origin: `oosst-spec/docs/03-scatt-feature-parity.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-PAR-002 Colour-interval model
The system SHALL satisfy this requirement: **Colour-interval model:** before-shot colour, after-shot colour and an ordered list of intervals {begin_ms, end_ms, colour} relative to the shot. Presets "OOSST default" and "SCATT classic". Optional trace-heading highlight of the last `display.trace_heading_ms` (default 0 = off; SCATT style 100 ms).

Priority: M (Must) · Milestone: M5 · Ref: 13 §10.2 · Origin: `oosst-spec/docs/03-scatt-feature-parity.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Custom colour intervals
- **WHEN** the user adds an interval begin_ms -300, end_ms 0 with a colour
- **THEN** the trace uses that colour for samples in the interval, and the preset is saved per client

#### Scenario: Colour-vision-safe palette
- **WHEN** the user selects the CVD palette
- **THEN** every interval colour comes from the CVD-safe palette

### Requirement: FR-PAR-003 Zoom shortcuts
The system SHALL satisfy this requirement: Zoom shortcuts: number keys zoom to rings (1 → ring 1 … 9 → ring 9, 0 → ring 10). Double-click a ring to zoom to it. Rubber-band zoom. Reset with double-click on the background or Esc. "Smooth zoom" animation option.

Priority: S (Should) · Milestone: M5 · Ref: 13 §5.1 · Origin: `oosst-spec/docs/03-scatt-feature-parity.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Ring and rubber-band zoom
- **WHEN** the user presses 0 or drags a rectangle
- **THEN** the view zooms smoothly to ring 10 or to the rectangle

### Requirement: FR-PAR-008 Preview mode (toggle)
The system SHALL satisfy this requirement: **Preview mode** (toggle): tracking and trace display run, but no shots are registered (sounds logged with reason `preview`). For setup and hold practice.

Priority: M (Must) · Milestone: M5 · Ref: 12 §2 · Origin: `oosst-spec/docs/03-scatt-feature-parity.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-PAR-011 Expose the camera's power-line-frequency control
The system SHALL satisfy this requirement: Expose the camera's power-line-frequency control. Detect brightness modulation (frame-to-frame mean-intensity oscillation at 100/120 Hz aliases) and warn about flickering light.

Priority: S (Should) · Milestone: M6 · Ref: 06 §5.3 · Origin: `oosst-spec/docs/03-scatt-feature-parity.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-PAR-012 Warn when a correction moves shots by more than the ring-8 scoring…
The system SHALL satisfy this requirement: Warn when a correction moves shots by more than the ring-8 scoring radius: suggest re-running calibration instead.

Priority: S (Should) · Milestone: M6 · Ref: 10 §6.6 · Origin: `oosst-spec/docs/03-scatt-feature-parity.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-PAR-019 Station lane / firing-point name and number, shown in the UI and…
The system SHALL satisfy this requirement: Station **lane / firing-point** name and number, shown in the UI and stored with sessions (prepares for multi-station).

Priority: S (Should) · Milestone: M7 · Ref: 14 §7 · Origin: `oosst-spec/docs/03-scatt-feature-parity.md`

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
