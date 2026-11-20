# Live View Specification

## Purpose
Requirements for live view. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: FR-LIVE-001 Live target rendered exactly from its definition, with zoom modes
The system SHALL satisfy this requirement: Live target rendered exactly from its definition, with zoom modes.

Priority: M (Must) · Milestone: M5 · Ref: 13 §5.1, §10.1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Rubber-band zoom
- **WHEN** the user drags a rectangle on the live target
- **THEN** the view zooms to that rectangle with a smooth animation, and a double-click on the background resets the zoom

### Requirement: FR-LIVE-002 Incremental live trace with colour modes, explicit gaps and dashed…
The system SHALL satisfy this requirement: Incremental live trace with colour modes, explicit gaps and dashed interpolation. It persists until the next episode. Optional ghost.

Priority: M (Must) · Milestone: M5 · Ref: 13 §10.2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Trace smoothing setting
- **WHEN** the user enables trace smoothing
- **THEN** the live trace draws the smoothed polyline from the core and the raw samples stay unchanged

#### Scenario: On-target glow
- **WHEN** the aim point is inside the 10.0 zone and on_target_glow is on
- **THEN** the target shows the glow, and the glow stops when the aim point leaves the 10.0 zone

### Requirement: FR-LIVE-003 Last-shot card, series strip and classic-column shot table (column…
The system SHALL satisfy this requirement: Last-shot card, series strip and classic-column shot table (column choice per client).

Priority: M (Must) · Milestone: M5 · Ref: 13 §5.1, §5.3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Last-shot card shows the display number
- **WHEN** the newest valid shot has display_number 3 and record number 4
- **THEN** the last-shot card shows "#03" and the live panel shows "AT SHOT 03"

#### Scenario: Series strip after undo
- **WHEN** the user undoes the last shot of the current series
- **THEN** the series strip shows one shot less and the series total drops by the score of that shot

### Requirement: FR-LIVE-004 Distance mode for reading from the shooting position
The system SHALL satisfy this requirement: Distance mode for reading from the shooting position.

Priority: M (Must) · Milestone: M5 · Ref: 13 §5.1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-LIVE-006 Controls
The system SHALL satisfy this requirement: Controls: pause/resume, undo, end, next phase, sighter toggle.

Priority: M (Must) · Milestone: M5 · Ref: 13 §5.1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-LIVE-007 Calibration nudge pad
The system SHALL satisfy this requirement: Calibration nudge pad.

Priority: M (Must) · Milestone: M5 · Ref: 13 §5.1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-LIVE-008 On-target glow and running aiming-time counter
The system SHALL satisfy this requirement: On-target glow and running aiming-time counter.

Priority: S (Should) · Milestone: M5 · Ref: 13 §5.1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-LIVE-005 Phase and timer display with signals
The system SHALL satisfy this requirement: Phase and timer display with signals.

Priority: M (Must) · Milestone: M7 · Ref: 13 §5.1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Countdown with tenths
- **WHEN** a timed phase has less than 10 s left
- **THEN** the timer shows the remaining time as `ss.t` with tenths, and above 10 s it shows `mm:ss`

#### Scenario: Remaining shots
- **WHEN** a phase has a shot quota
- **THEN** the timer bar shows the phase label and the remaining shots of the quota

#### Scenario: Window state and light frame
- **WHEN** a window opens and the client signal choice is `play` or `visual`
- **THEN** the client shows a green full-window frame with the label until the window closes, and then a red frame

#### Scenario: Distance mode keeps the timer
- **WHEN** distance mode is on during a timed phase
- **THEN** the timer and the window state stay visible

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
