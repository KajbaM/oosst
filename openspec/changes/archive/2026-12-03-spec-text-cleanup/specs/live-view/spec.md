## MODIFIED Requirements

### Requirement: FR-LIVE-005 Phase and timer display with signals
The Live view SHALL show the phase label, the phase timer (`mm:ss`, and `ss.t` below 10 s) and the remaining shots of the quota. When the client signal choice is `play` or `visual`, the view SHALL show the window state as a green or red full-window frame. Distance mode SHALL keep the timer and the window state visible.

Priority: M (Must) · Milestone: M7 · Ref: 13 §5.1 · Origin: `docs/archive/04-functional-requirements.md`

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

## RENAMED Requirements

- FROM: `### Requirement: FR-LIVE-002 Incremental live trace with colour modes, explicit gaps and dashed…`
- TO: `### Requirement: FR-LIVE-002 Incremental live trace with explicit gaps`

- FROM: `### Requirement: FR-LIVE-003 Last-shot card, series strip and classic-column shot table (column…`
- TO: `### Requirement: FR-LIVE-003 Last-shot card, series strip and shot table`

- FROM: `### Requirement: FR-LIVE-006 Controls`
- TO: `### Requirement: FR-LIVE-006 Session controls in the Live view`
