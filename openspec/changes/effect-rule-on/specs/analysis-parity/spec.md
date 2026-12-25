## MODIFIED Requirements

### Requirement: FR-PAR-001 Auto-replay after shot
When the live trace of a shot is finished (after the post-shot window), the Live view SHALL wait `live.auto_replay.pause_ms` (default 1000) and then replay the trace of the shot on the live target at `live.auto_replay.speed_pct` (default 100 %). A new aiming episode SHALL stop the replay. Auto-replay SHALL be on by default (`live.auto_replay.enabled`).

Priority: M (Must) · Milestone: M5 · Ref: 13 §5.1 · Origin: `docs/design/03-analysis-feature-set.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user sets "Auto replay pause (ms)" to 1500 and "Auto-replay rate (%)" to 50, selects "Auto replay", and a shot trace finishes (E2E-16)
- **THEN** the auto-replay starts 1400 ms or more after the trace finished, with the replay speed 0.5

#### Scenario: A new episode stops the replay
- **WHEN** the aim leaves the canvas for the outside hold and comes back during the auto-replay
- **THEN** the new trace starts at the first sample after the return, the replay stops, and the replay position is cleared

#### Scenario: The first picture of a new episode
- **WHEN** the first sample of a new episode arrives while a replay plays (`web/src/TargetView.test.tsx`)
- **THEN** the first picture of the new episode shows its complete trace without a replay position, and a late animation frame of the former replay changes nothing
