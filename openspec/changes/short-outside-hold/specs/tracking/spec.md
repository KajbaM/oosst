## MODIFIED Requirements

### Requirement: FR-TRK-002 Episode segmentation (start, end, consecutive shots)
The system SHALL segment the aim into episodes. After the post-shot window of a shot, it SHALL hold the trace until the aim is off the canvas, or the target is lost, for `trace.outside_hold_ms`. While held, it SHALL record the aim as held runs; a gap over `trace.trace_gap_ms` starts a new run. A promoted shot SHALL get the run that contains its shot time.

Priority: M (Must) · Milestone: M2 · Ref: 08 §7 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Target loss re-arms the held trace
- **WHEN** the post-shot window of shot 1 has ended, the camera then sees no target for 1600 ms with `trace.outside_hold_ms` = 1500, and the aim then comes back inside the canvas
- **THEN** a new episode starts at the first sample after the return, and the next shot is accepted with its own trace

#### Scenario: A short loss does not re-arm
- **WHEN** the post-shot window of shot 1 has ended and the camera sees no target for 1000 ms with `trace.outside_hold_ms` = 1500
- **THEN** the trace stays held, and a shot after the return is rejected with `not_aiming`

#### Scenario: Promoted shot gets the held run
- **WHEN** the trace is held, the camera sees the aim inside the canvas from 10.0 s to 14.0 s, a sound at 13.0 s is rejected with `not_aiming`, and the user promotes it
- **THEN** the shot has the trace start 10.0 s, an episode that contains the shot, metrics from the samples of that run, and the History replay shows the samples from 10.0 s to the end of the post-shot window

#### Scenario: Promoted shot gets an earlier episode
- **WHEN** a sound in episode A is rejected by a gate, episode B starts, and the user then promotes the sound
- **THEN** the shot has the trace start of episode A, not of episode B and not its own shot time

#### Scenario: Held samples do not change the live display
- **WHEN** the trace is held and the camera sees the aim inside the canvas
- **THEN** the live target still shows the completed trace of the last shot and does not draw the held samples

#### Scenario: Target loss before the decision
- **WHEN** the aim is on the target at the shot time, the target is lost 10 ms later, and the decision comes 60 ms after the loss
- **THEN** the shot is recorded in the episode of the shot time, and the loss still counts for `trace.outside_hold_ms`

#### Scenario: Sound after the target loss
- **WHEN** the target is lost and a sound comes 60 ms later
- **THEN** the sound is rejected with `not_aiming`

#### Scenario: Short outside hold and a target loss after the shot
- **WHEN** `trace.outside_hold_ms` is 100, the target is lost 15 ms after the shot, and the decision comes 165 ms after the shot (`fr_trk_002_a_short_outside_hold_waits_for_the_shot_decision`)
- **THEN** the shot is accepted, and a trace without a shot ends 300 ms after the loss
