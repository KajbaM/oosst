# Proposal: aim-record-per-frame

## Why

A9 asks for raw recording, and docs/16 §5.3 gives `aim.v1` one record for each processed camera frame. The station stored the trace samples only. A rejected frame, a spike and a frame without a target left no data, so a stored session could not show why a trace has a gap or how many frames the pipeline dropped (`openspec/GAPS.md`). The frame number of a record counted the valid samples and not the camera frames, so a recompute from raw detections wrote wrong frame numbers in the interpolation record of a shot.

## What Changes

- While a session runs, the station stores one `aim.v1` record for each processed camera frame, with the raw detection, the confidence, the methods and the flags of the tracker (FR-DATA-003).
- The new flag bit 14 `OFF_TRACE` marks a valid sample that is in no trace. The trace readers leave it out.
- Only a break marker (`REJECTED` without a reason) breaks a stored trace. A rejected frame in a trace does not.
- The record has the camera frame number.

## Capabilities

### Modified Capabilities

- `data-storage`: FR-DATA-003.

## Impact

- Station: session actor (sample path, write queue), `history/aim.rs`. The metrics, the replay and the scores do not change.
- Storage: about 2.8 kB/s before compression while a camera session runs, also between the shots. The record format and the schema version do not change. An older station that reads a newer session sees each rejected frame as a break of the trace (accepted: no forward compatibility).
- docs/08 §8.1, docs/16 §5.3, docs/21 Q-DATA-5, `openspec/GAPS.md`.
