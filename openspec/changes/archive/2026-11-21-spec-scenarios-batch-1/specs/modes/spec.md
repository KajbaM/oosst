## MODIFIED Requirements

### Requirement: FR-MOD-001 Phase engine executing oosst.preset.v1 presets, as pure functions of…
The core SHALL run the phases, timers and signals of an `oosst.preset.v1` preset as pure functions of the session time and the session commands.

Priority: M (Must) · Milestone: M1/M7 · Ref: 12 §3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the engine runs the same preset with the same commands at the same session times twice
- **THEN** both runs give the same phase sequence, the same timer values and the same signal times, and a pause stops the phase timers
