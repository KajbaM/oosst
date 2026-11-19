## ADDED Requirements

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
