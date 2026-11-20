## ADDED Requirements

### Requirement: FR-SET-012 Show each setting's effective value and source layer
The system SHALL show for each setting its effective value and the layer that gives the value: the built-in default, the app settings or the current equipment profile.

Priority: S (Should) · Milestone: M8 · Ref: 14 §6 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Default value
- **WHEN** no layer sets `metrics.followthrough_ms`
- **THEN** the settings answer has no `sources` entry for the key, and the form shows the source "Default"

#### Scenario: App settings value
- **WHEN** the app settings set `metrics.followthrough_ms` to 700
- **THEN** `sources["metrics.followthrough_ms"]` is `app`, and the form shows the source "App settings"

#### Scenario: Equipment profile value
- **WHEN** the current equipment profile sets `d1.threshold`
- **THEN** `sources["d1.threshold"]` is `equipment` even when the app settings also set the key, and the form shows "Equipment profile" with the profile name

#### Scenario: Reset to default
- **WHEN** the user resets a key and no layer sets it any more
- **THEN** the key has no `sources` entry and the form shows "Default"
