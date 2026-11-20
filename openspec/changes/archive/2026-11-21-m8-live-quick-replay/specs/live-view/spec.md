## ADDED Requirements

### Requirement: FR-LIVE-009 Quick replay of the last shot (overlay)
The live target SHALL replay the trace of the last shot on request, on the live target itself, without leaving the live view.

Priority: S (Should) · Milestone: M8 · Ref: 13 §5.1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Space replays the last shot
- **WHEN** a shot has a trace and the user presses Space in the live view
- **THEN** the trace of the last shot replays on the live target, and Space again pauses the replay

#### Scenario: Replay button
- **WHEN** the user selects "Replay trace"
- **THEN** the same replay starts

#### Scenario: Auto-replay
- **WHEN** auto-replay is on and the post-shot window and the pause have ended
- **THEN** the replay starts by itself, and a new aiming episode stops it (E2E-16)
