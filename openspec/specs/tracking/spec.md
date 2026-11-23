# Tracking Specification

## Purpose
Requirements for tracking. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: FR-TRK-001 Aiming state machine NO_TARGET / TRACKING / HOLD_LOST
The core SHALL run the aiming state machine of docs/08 §7 on the released tracker samples: NO_TARGET goes to TRACKING after `tracking.acq_frames` (default 3) consecutive valid samples, TRACKING goes to HOLD_LOST when the rejected samples last longer than the gap break, and one valid sample gives TRACKING again with a new polyline segment.

Priority: M (Must) · Milestone: M2 · Ref: 08 §7 · Origin: `oosst-spec/docs/04-functional-requirements.md`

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
The system SHALL satisfy this requirement: Episode segmentation (start, end, consecutive shots).

Priority: M (Must) · Milestone: M2 · Ref: 08 §7 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-TRK-003 Store non-shot episodes ≥ trace_min_duration_ms
When `trace.store_nonshot` is true (default), the station SHALL store a non-shot episode that lasts `trace.trace_min_duration_ms` (default 2000) or longer, and SHALL count each shorter non-shot episode that it discards in `episodes_discarded`, which the End of session summary shows as "Discarded episodes".

Priority: M (Must) · Milestone: M4 · Ref: 08 §7 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the aim is on the target for 1 s and leaves the canvas, then a new episode holds for 3 s without a shot and leaves the canvas
- **THEN** the 1 s episode is not stored and the discarded count is 1, and the 3 s episode is stored as a non-shot episode with the end reason `target_lost` and a length of 2 s or more

### Requirement: FR-TRK-004 Record the post-shot (follow-through) window for every shot
The station SHALL keep each shot episode open for `trace.post_shot_ms` (default 1500) after the shot, SHALL end it with the reason `post_shot`, and SHALL mark the shot `followthrough_complete`.

Priority: M (Must) · Milestone: M4 · Ref: 08 §7 · Origin: `oosst-spec/docs/04-functional-requirements.md`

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
The core SHALL compute the tracking quality as valid samples over expected samples in percent (camera: valid tracker samples over processed frames; simulator and replay: the covered time over the median sample interval). The footer SHALL show the value on every view, with the level `warn` below `ui.footer.tracking_warn_pct` (default 98 %).

Priority: M (Must) · Milestone: M5 · Ref: 08 §6.3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the tracker diagnostics report 900 valid samples for each 1000 processed frames
- **THEN** the footer item `track` shows "90.0%" with the level `warn`, also on the Diagnostics view

#### Scenario: Quality from the live trace
- **WHEN** the simulator trace has no missing sample
- **THEN** the footer item `track` shows "100.0%" with the level `ok`

#### Scenario: Missing samples lower the quality
- **WHEN** a trace of 10 ms samples over 1 s has a gap of 190 ms
- **THEN** the core gives 82 valid of 101 expected samples, and with no expected sample it gives no value
