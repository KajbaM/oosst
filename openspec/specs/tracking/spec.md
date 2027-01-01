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

#### Scenario: The live view re-arms with the station
- **WHEN** the trace is held, the camera sees no target for 1510 ms with `trace.outside_hold_ms` = 1500, and the aim then comes back (`fr_trk_002_loss_of_held_trace_reaches_the_clients`)
- **THEN** the station sends `tracking_lost` with the time of the first frame without a target, and the live trace of a client starts at the same sample as the trace of the station

#### Scenario: Late frames of a loss give its start
- **WHEN** the trace is held, a loaded host reports a camera stall 500 ms after the last frame, and the delayed frames then show that the target was lost for 1600 ms (`fr_trk_002_a_stall_before_the_loss_rearms_the_trace`)
- **THEN** the loss counts from its first frame, not from the report of the stall, and the next shot is accepted

#### Scenario: A trace too short for an episode ends after a loss
- **WHEN** the camera sees an aim in one frame, then no target for 10 s, and then the aim up to a shot (`fr_trk_002_trace_without_an_episode_ends_after_a_loss`)
- **THEN** the trace of the shot starts at the return of the aim, not at the single frame

#### Scenario: A return inside the post-shot window starts an episode
- **WHEN** `trace.outside_hold_ms` is 500, the target is lost from 0.1 s to 0.9 s after a shot, and the aim then stays on the target up to the next shot (`fr_trk_002_return_inside_the_post_shot_window_starts_an_episode`)
- **THEN** a new trace and a new episode start at the end of the post-shot window, and the next shot belongs to this episode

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

#### Scenario: Another length of the window
- **WHEN** a session has `trace.post_shot_ms` = 3000, a shot comes at 3.0 s, and the aim stays on the target up to 7.0 s (`fr_trk_004_post_shot_setting_sets_the_length_of_the_trace`, `fr_trk_004_wasm_post_shot_time_of_the_session`)
- **THEN** the live trace of the station, the live trace of the browser and the History replay end at 6.0 s, and the shot is not `followthrough_complete` before this time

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

### Requirement: FR-TRK-007 Camera stall and late samples
The station SHALL report a target loss for a camera stall when, for longer than `trace.gap_break_ms`, the camera gives no frame and the tracker releases no sample. It SHALL also report the loss when no sample comes for 1 s while the camera gives frames. A delay between a frame and its sample SHALL NOT give a loss or a break of the trace. In a replay, the check SHALL use the frame times on the data clock.

Priority: M (Must) · Milestone: - · Ref: 08 §7

#### Scenario: Late samples
- **WHEN** a sample comes 192 ms after its frame, and the next group of samples comes 150 ms later while the camera gives frames (`crates/oosst-station/src/camera/platform/tests.rs`)
- **THEN** the station reports no loss

#### Scenario: Silent camera
- **WHEN** the camera gives no frame for longer than the gap break
- **THEN** the station reports the loss

#### Scenario: Pipeline without samples
- **WHEN** the camera gives frames, but the tracker releases no sample for more than 1 s
- **THEN** the station reports the loss

### Requirement: FR-TRK-008 Change from a wrong disc to the target
While the aim point is more than 3 disc radii from the tracked disc, the tracker SHALL search the full frame every 100 ms, and again in the next frame when it finds another disc. It SHALL change to a disc that both searches find, that is nearer to the aim point, and that looks like the target at least 0.8 times as much. The trace SHALL break at the change. The tracker SHALL NOT do this search while the aim is nearer to the tracked disc.

Priority: M (Must) · Milestone: - · Ref: 08 §3

#### Scenario: Object in the image before the target
- **WHEN** the tracker follows a dark object, and then the target comes to the aim point while the object stays in the image (`crates/oosst-core/src/vision/rival_tests.rs`)
- **THEN** the samples come from the target after at most 0.2 s, and the first of them starts a new part of the trace

#### Scenario: Target of the next lane
- **WHEN** two targets with almost the same look are in the image, and the gun moves from one to the other
- **THEN** the tracker changes one time to the target at the aim point

#### Scenario: Aim on the target
- **WHEN** the aim moves up to 2.9 radii from the disc for 3 s, and an object with a better look is in the image
- **THEN** the tracker does no full-frame search and all samples are valid

### Requirement: FR-TRK-006 Several shots in one trace in a rapid-fire window
In a rapid-fire window with shots left, the station SHALL accept the next shot without a target exit, in the same trace and episode, and the refractory time SHALL be at most 500 ms. A rapid-fire window has 2 or more shots and at most `trace.rapid_fire_shot_s` (default 10, 0 = off) for each shot. The metrics of a shot SHALL use only the samples after the previous counted shot.

Priority: M (Must) · Milestone: M8 · Ref: 08 §7, 11 §2.1 · Origin: `rapid-fire-series`

#### Scenario: Five shots in 4 s
- **WHEN** a window of 4 s takes 5 shots, and the user fires 5 shots with the aim always on the target
- **THEN** the station accepts the 5 shots with the numbers 1 to 5, they have one episode, each shot has its follow-through, and the aiming time of the shots 2 to 5 starts after the previous shot

#### Scenario: Slow shots in a rapid-fire window
- **WHEN** the shots of a window of 20 s for 5 shots come each 4 s, later than the post-shot window of the previous shot
- **THEN** the station accepts them in one episode, which ends with the window when shots are missing

#### Scenario: End of the series
- **WHEN** the last shot of the window is accepted, and a sound comes 3 s later with the aim still on the target
- **THEN** the station rejects the sound with `not_aiming`

#### Scenario: Target exit in the window
- **WHEN** the aim is off the target for 2 s in a rapid-fire window with shots left and then comes back
- **THEN** a new trace starts, and it takes the next shot

#### Scenario: Other windows
- **WHEN** a window has 5 shots in 51 s, or one shot, or `trace.rapid_fire_shot_s` is 0
- **THEN** the station rejects a second shot without a target exit with `not_aiming`

#### Scenario: Sound preset for cartridge guns
- **WHEN** the sound preset is `live_cartridge` (refractory time 800 ms), and five shots come 0.7 s apart in a rapid-fire window
- **THEN** the station accepts the five shots, and in each other window it rejects a sound 700 ms after a shot with `refractory`

#### Scenario: Live view
- **WHEN** the station accepts a shot in a rapid-fire window with shots left
- **THEN** `shot.created` has `more_shots_until_us`, and the live target continues the trace without the text about a target exit

#### Scenario: Live values of the second shot
- **WHEN** the second shot of a rapid-fire trace comes 0.4 s after the first one, with a control time of 1 s (`crates/oosst-core/src/live.rs`)
- **THEN** the Live and Coach views show the same values as the shot table: they use only the samples after the first shot
