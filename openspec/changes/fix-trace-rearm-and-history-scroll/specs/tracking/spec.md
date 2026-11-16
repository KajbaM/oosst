## MODIFIED Requirements

### Requirement: FR-TRK-002 Episode segmentation (start, end, consecutive shots)
The system SHALL satisfy this requirement: Episode segmentation (start, end, consecutive shots).

After the post-shot window of a shot, the system SHALL hold the trace until the aim stays outside the whole target canvas, or the detected target stays lost, for `trace.outside_hold_ms`. A target loss SHALL count toward this time whatever the aiming state is. While the trace is held, the system SHALL record the aim samples as held runs. A gap longer than `trace.trace_gap_ms` starts a new held run. A promoted shot SHALL belong to the aiming run that contains its shot time, with that run's start, a stored episode, its trace and its metrics.

Priority: M (Must) · Milestone: M2 · Ref: 08 §7 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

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
