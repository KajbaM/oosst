## MODIFIED Requirements

### Requirement: FR-MOD-001 Phase engine as pure functions of time
The core SHALL run the phases, timers and signals of an `oosst.preset.v1` preset as pure functions of the session time and the session commands.

Priority: M (Must) · Milestone: M1/M7 · Ref: 12 §3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the engine runs the same preset with the same commands at the same session times twice
- **THEN** both runs give the same phase sequence, the same timer values and the same signal times, and a pause stops the phase timers

#### Scenario: Shot just before the end of the last phase
- **WHEN** the last window closes and ends the session, and the decision of a shot in this window comes 100 ms later
- **THEN** the shot counts in this window, the session stays ENDED, and a sound after the end gives no shot

#### Scenario: Shot just before a target change
- **WHEN** the decision of a shot comes after the phase of the shot ended and the next phase has another target
- **THEN** the shot has the target of its own phase and the score on that target
