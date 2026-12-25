## MODIFIED Requirements

### Requirement: FR-MOD-007 ISSF-conformity flag in summaries (pauses or modified timing)
The end summary and the History summary SHALL show "not ISSF-conform" with the reason when a match phase was paused or its timing was modified.

Priority: S (Should) · Milestone: M7 · Ref: 12 §7 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Paused match is not conform
- **WHEN** the user pauses a timed match phase and ends the session
- **THEN** the end summary and the History summary show "not ISSF-conform" with the reason "paused"

#### Scenario: Extended time is not conform
- **WHEN** the user runs `timer.extend` in a match phase
- **THEN** the summaries show "not ISSF-conform" with the reason for the modified timing

#### Scenario: Extensions have a limit
- **WHEN** the user runs `timer.extend` with a time that makes all extensions of the phase longer than 86400 s
- **THEN** the station refuses the command with `invalid_args`, and the end time of the phase stays the same
