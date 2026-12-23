# Proposal: shot-before-target-loss

## Why

The decision of a shot comes some time after the shot: the station waits for a camera sample after the shot time. The rule that connects a shot to the live trace used the state of the trace at the decision, not at the shot. When the target was lost between the shot and the decision, the station rejected the shot with `not_aiming` and the text "Move aim outside the target and return before the next shot". Recoil and a short camera stall do this. The latency test found it: on a busy computer, the first shot was lost in several runs, although the frames before and after the shot were complete.

## What Changes

- A shot belongs to the live trace when the aim was on the target at the shot time. A target loss or an aim outside the canvas that starts after the shot time does not reject the shot.
- The loss still counts for the re-arm of the trace.
- A sound after the start of the loss is still rejected.

## Capabilities

### Modified Capabilities

- `tracking`: FR-TRK-002.

## Impact

- Core: `LiveTrace::can_shoot_at`.
- Station: no change. New tests in `session_actor/tests_rearm.rs`.
- docs/08 §7.
