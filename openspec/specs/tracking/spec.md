# Tracking Specification

## Purpose
Tracking of the aim over time: the aiming state machine, episodes, non-shot episodes, the post-shot window and the tracking quality. Narrative: `docs/design/08-vision-pipeline.md` §6.3 and §7.

## Requirements

### Requirement: FR-TRK-001 Aiming state machine NO_TARGET / TRACKING / HOLD_LOST
The core SHALL run the aiming state machine of docs/08 §7 on the released tracker samples: NO_TARGET goes to TRACKING after `tracking.acq_frames` (default 3) consecutive valid samples, TRACKING goes to HOLD_LOST when the rejected samples last longer than the gap break, and one valid sample gives TRACKING again with a new polyline segment.

Priority: M (Must) · Milestone: M2 · Ref: 08 §7 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the machine gets two valid samples and one rejected sample, then `acq_frames` valid samples
- **THEN** the state stays NO_TARGET with no episode after the first three samples, and changes to TRACKING with an episode start at the first of the consecutive valid samples

#### Scenario: Hold lost and back
- **WHEN** the machine is in TRACKING and gets rejected samples up to the gap break, then one more rejected sample, then one valid sample
- **THEN** the state stays TRACKING up to the gap break (inclusive), changes to HOLD_LOST, and changes back to TRACKING with a new segment and no new episode

#### Scenario: Rejected samples reach the aiming state machine
- **WHEN** the tracker rejects camera samples for acq_frames consecutive frames during TRACKING
- **THEN** the session actor receives each rejected sample with its reject reason and the aiming state changes to HOLD_LOST without a timeout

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

### Requirement: FR-TRK-003 Store non-shot episodes ≥ trace_min_duration_ms
When `trace.store_nonshot` is true (default), the station SHALL store a non-shot episode that lasts `trace.trace_min_duration_ms` (default 2000) or longer, and SHALL count each shorter non-shot episode that it discards in `episodes_discarded`, which the End of session summary shows as "Discarded episodes".

Priority: M (Must) · Milestone: M4 · Ref: 08 §7 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the aim is on the target for 1 s and leaves the canvas, then a new episode holds for 3 s without a shot and leaves the canvas
- **THEN** the 1 s episode is not stored and the discarded count is 1, and the 3 s episode is stored as a non-shot episode with the end reason `target_lost` and a length of 2 s or more

### Requirement: FR-TRK-004 Record the post-shot (follow-through) window for every shot
The station SHALL keep each shot episode open for `trace.post_shot_ms` (default 1500) after the shot, SHALL end it with the reason `post_shot`, and SHALL mark the shot `followthrough_complete`.

Priority: M (Must) · Milestone: M4 · Ref: 08 §7 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the simulator fires shots in a session
- **THEN** each shot has its own shot episode that ends at the shot time plus 1500 ms, the shot is `followthrough_complete`, the station sends `episode.start` and `episode.end` for each episode, and the aiming state is `NO_TARGET` at the end

#### Scenario: Window still open
- **WHEN** a shot at 3.0 s is followed by samples up to 4.4 s
- **THEN** the episode is still open, and it ends with `post_shot` at 4.5 s when the samples reach 4.6 s

#### Scenario: Consecutive shots
- **WHEN** a second shot comes 0.5 s after the first shot in the same episode
- **THEN** the post-shot window runs from the second shot, and the episode keeps both shot ids

### Requirement: FR-TRK-005 Compute the tracking-quality ratio and show it in the footer
The core SHALL compute the tracking quality as valid samples over expected samples in percent (camera: the valid samples plus the lost ones between two valid samples at most `trace.trace_gap_ms` apart; simulator and replay: the covered time over the median sample interval). The footer SHALL show the value on every view, with the level `warn` below `ui.footer.tracking_warn_pct` (default 98 %).

Priority: M (Must) · Milestone: M5 · Ref: 08 §6.3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the tracker diagnostics report 100 lost samples in the aim for each 900 valid samples
- **THEN** the footer item `track` shows "90.0%" with the level `warn`, also on the Diagnostics view

#### Scenario: Quality from the live trace
- **WHEN** the simulator trace has no missing sample
- **THEN** the footer item `track` shows "100.0%" with the level `ok`

#### Scenario: Missing samples lower the quality
- **WHEN** a trace of 10 ms samples over 1 s has a gap of 190 ms
- **THEN** the core gives 82 valid of 101 expected samples, and with no expected sample it gives no value

#### Scenario: Gun down between two shots
- **WHEN** the target is not in the image for longer than `trace.trace_gap_ms`, and no sample is lost while the gun is on the target
- **THEN** the counter `lost_in_aim` stays the same, the footer item `track` shows "100.0%", and it shows "--" after 10 s without a target
