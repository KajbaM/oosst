## MODIFIED Requirements

### Requirement: FR-MOD-009 Implicit window cues, quotas and extra-shot handling for windowed phases
In a windowed phase, the engine SHALL emit the implicit window cues of docs/12 §3.2 without entries in `signals`. A shot beyond the shot count of its window SHALL be out of window and SHALL NOT count toward the phase quota. In a phase without windows, each shot above the phase quota SHALL be out of window.

Priority: M (Must) · Milestone: M7 · Ref: 12 §3.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Implicit series cues
- **WHEN** a `series` window runs
- **THEN** the engine emits voice `ready` at series start, voice `attention` when `ready_s` ends, light green and beep `short` at window open, and light red at window close, without entries in `signals`

#### Scenario: Extra shots do not fill the quota
- **WHEN** a shot exceeds the shot count of its window in a windowed phase
- **THEN** the shot is out of window, and it does not count toward the phase quota

#### Scenario: Restore into a full match
- **WHEN** a 10 m air pistol match is complete with 60 shots, and the user restores a match shot that was deleted before
- **THEN** the last of the 61 shots in time order is out of window, a new delete takes the flag away, and with the policy `reject` the engine refuses the restore
