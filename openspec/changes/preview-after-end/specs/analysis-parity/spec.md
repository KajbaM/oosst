## MODIFIED Requirements

### Requirement: FR-PAR-008 Preview mode (toggle)
While preview mode is on, the station SHALL track the aim and draw the trace, SHALL register no shot, and SHALL log each shot sound as a rejection with the reason `preview`. The session timers SHALL keep running in preview mode. `session.preview_mode` SHALL give the start value of the toggle.

Priority: M (Must) · Milestone: M5 · Ref: 12 §2 · Origin: `docs/design/03-analysis-feature-set.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user selects "Preview off" in a free-training session and the simulator fires a shot (E2E-15)
- **THEN** the button shows "Preview on" with `aria-pressed` true, the status shows PREVIEW, the trace gets more than 5 points, the shot request gets 409 with `preview`, the session has no shot and 1 or more `preview` rejections, and the Rejected shots list shows "Preview mode"

#### Scenario: Timers run in preview mode
- **WHEN** a 10 m air pistol qualification starts with preview on and a shot arrives at 10 s
- **THEN** the shot is rejected with `preview`, the first phase still ends by time at 900 s, a shot after preview is switched off is created, and preview cannot be switched on while the session is paused

#### Scenario: Preview at the shot time
- **WHEN** the preview is on from 2 s to 6 s, and the decisions of a shot at 1 s and of a shot at 4 s come after these changes, or the user promotes the sound of 4 s after 6 s
- **THEN** the shot at 1 s counts, and the engine refuses the shot at 4 s with `preview`

#### Scenario: Preview in a paused and in an ended session
- **WHEN** the user pauses a session with preview mode on, resumes it, and ends it (E2E-15)
- **THEN** the paused session shows the PREVIEW sign without the button, and the ended session shows neither the sign nor the button
