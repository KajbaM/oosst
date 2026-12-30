## MODIFIED Requirements

### Requirement: FR-LIVE-011 Text about the next shot and a rejected shot
While the trace of a shot is held (FR-TRK-002), the Live view SHALL tell the user to move the aim off the target before the next shot. While the aim is off the target, it SHALL show the elapsed and the necessary time. After this time, it SHALL tell that the next shot can come. The list of the rejected shots SHALL show the newest one, with its reason as a text, and SHALL give the number of the older ones.

Priority: M (Must) · Milestone: M8 · Ref: 08 §7 · Origin: `target-exit-text`

#### Scenario: Aim stays on the target
- **WHEN** the follow-through of a shot has ended and the aim is still on the target
- **THEN** the trace state shows "NEXT SHOT: FIRST MOVE THE AIM OFF THE TARGET"

#### Scenario: Aim leaves the target
- **WHEN** the aim is off the target for 0.7 s with `trace.outside_hold_ms` = 1500
- **THEN** the trace state shows "OFF THE TARGET 0.7 / 1.5 s", and after 1.5 s it shows "READY FOR THE NEXT SHOT"

#### Scenario: Shot too early
- **WHEN** a sound comes while the aim is still on the target after a shot
- **THEN** the list Rejected shots shows "Not aiming" and "Move aim outside the target and return before the next shot"

#### Scenario: Many rejected shots
- **WHEN** three shots are rejected, for example dry shots in a preparation phase that accepts no shots (`web/src/RejectedShots.test.tsx`)
- **THEN** the list shows the newest one and "Older (2)", and after a click on this text it shows all three, each with its button
