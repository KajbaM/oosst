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

### Requirement: FR-PAR-010 Target print option "plain black disc" (no ring lines or numbers…
The target print tool SHALL have the style "plain black disc". In this style the black area is one solid disc, with no ring lines, numbers, white dot or aiming lines inside it. Ring lines outside the black area SHALL be an option. "Plain black disc" SHALL be the default style, because it makes detection more robust.

Priority: M (Must) · Milestone: M8 · Ref: 13 §9 · Origin: `oosst-spec/docs/03-scatt-feature-parity.md`

#### Scenario: Plain black disc is the default
- **WHEN** a client opens the target print tool for the first time
- **THEN** the style is "plain black disc"

#### Scenario: Nothing inside the black area
- **WHEN** the user exports 25 m Rapid Fire Pistol in the style "plain black disc"
- **THEN** the export has one filled black disc of 500 · k mm, and no white line, ring line or aiming line inside it

#### Scenario: Ring lines outside the black are an option
- **WHEN** the user exports 10 m Air Pistol in the style "plain black disc" with "ring lines outside the black" on
- **THEN** the export has the ring lines of rings 1 to 6 and no ring line inside the black disc
- **AND WHEN** the option is off
- **THEN** the export has only the black disc, the card outline, the centre marks, the rulers and the footer

#### Scenario: Full official target
- **WHEN** the user selects the style "full official target"
- **THEN** the export has every ring of the definition, with white ring lines inside the black area and the white parts of the definition, such as the 10-dot or the white aiming lines

#### Scenario: Scoring does not depend on the style
- **WHEN** the user practises on a target printed in either style
- **THEN** scores come from the target geometry in nominal mm, with the same values for both styles
