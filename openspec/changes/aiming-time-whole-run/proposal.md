## Why

The aiming time T of a shot was too small in a live session when the aim stayed on the target for more than 5.5 s. The station gave the metrics only the last 5.5 s before the shot: the longest control time and a margin. The aiming time is the only metric that reads the whole stay. An aim of 12 s gave 5.5 s in the last-shot card, in the shot table, in the stored values and in the session statistics. A read of the shot in History gave 12 s.

## What Changes

- The station gives the metrics of a shot all samples of its aiming run, at the decision, after the follow-through and for a promoted shot.
- The samples that the station keeps for each shot do not change, so the memory of a long session does not change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `metrics`: FR-MET-001, a scenario for a long aiming time.

## Impact

- `oosst-station`: `session_actor/shots.rs`. The core, the scoring and the data formats do not change.
- Sessions recorded before this change keep the small value in their stored metrics until a recompute. The station recomputes each ended session that another core version derived, when it starts and no session is active (docs/16 §6). So the correction needs a release with a new version. The raw samples are complete (A9).
- `docs/design/11` §2.1.
