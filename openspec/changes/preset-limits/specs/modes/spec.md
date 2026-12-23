## MODIFIED Requirements

### Requirement: FR-MOD-005 Preset editor with validation, timeline preview and JSON import/export
The Presets page SHALL let the user copy a preset, and edit, import and export custom presets as JSON. The station SHALL validate each preset with the core before it stores it, and SHALL keep the built-in presets read-only. The editor SHALL show a timeline preview with the durations and signal times that the core calculates.

Priority: S (Should) · Milestone: M7 · Ref: 12 §6 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Copy a built-in preset
- **WHEN** the user copies `issf_10m_ap_qualification` on the Presets page and saves it with a new name
- **THEN** the library stores a custom preset with a new id, and the New session dialog lists it

#### Scenario: Validation refuses a bad preset
- **WHEN** the user saves a preset with a window shorter than 1 s, or a timed phase without a shot limit
- **THEN** the station refuses it with 400 `invalid_args`, and the editor shows the core problem text at the field

#### Scenario: Timeline preview
- **WHEN** the user opens the timeline preview of a preset
- **THEN** the editor shows the total duration and the time of each signal, calculated by the core, with a min and max value for random durations

#### Scenario: Import and export
- **WHEN** the user exports a custom preset and imports the file again
- **THEN** the imported preset has the same JSON content and a new id, and an import with an unknown field is refused

#### Scenario: Built-in presets are read-only
- **WHEN** a client sends PATCH or DELETE for a built-in preset id
- **THEN** the station refuses it with 409 `conflict`

#### Scenario: Limits of a preset
- **WHEN** the user saves a preset with 4000000000 windows, or with a duration above 24 h
- **THEN** the station refuses it at once with 400 `invalid_args`, and the problem names the field and its limit
