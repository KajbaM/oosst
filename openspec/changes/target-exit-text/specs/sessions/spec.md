## MODIFIED Requirements

### Requirement: FR-SES-003 Pause with shot rejection and a timer stop
While a session is paused, the engine SHALL reject each shot with the reason `paused` and SHALL stop the session active time and the phase timer. The setting `session.pause_stops_timer` false, or the preset, SHALL keep the phase timer running.

Priority: M (Must) · Milestone: M4 · Ref: 12 §2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a 10 m air pistol qualification is paused at 100 s of the match phase for 3600 s, and a shot arrives while it is paused
- **THEN** the shot is rejected with `paused`, the remaining phase time stays at 4410 s, the active time stays at 100 s, the phase ends at 8110 s, and the summary has 1 `paused` rejection, the active time 4510 s, the paused time 3600 s and the non-conformity "paused timed match"

#### Scenario: Pause in the live view (E2E-05)
- **WHEN** the user selects Pause session and the simulator fires a shot
- **THEN** the station answers 409 with `paused`, the session has no shot and 1 `paused` rejection, the Rejected shots list shows "Paused", and `elapsed_us` and the shown clock do not change until Resume

#### Scenario: Timers keep running when configured
- **WHEN** `session.pause_stops_timer` is false and the session is paused during the match phase
- **THEN** shots are still rejected with `paused`, and the phase ends by time at the unchanged phase end
