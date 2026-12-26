## Why
The result of a replay must not depend on the computer. Three defects broke this rule:

- The dataset camera calculated its first frame from the time since the start of the station. So each replay skipped the first frames of the dataset and did not count them: 9 frames on a fast computer, and 408 frames with a disk that needs 1 s for a sync. When the start needed more time than the first shot of the dataset, the first shot was missing. This is the cause of the replay of 2026-12-25 that gave 1 shot and then 2 shots (`openspec/GAPS.md`).

- A replay waits for each write to the library. When a write was longer than the interval of the periodic writes (0.35 s), the next write was due at once. The session actor then ran one command for each write. With a disk that needs 1 s for a sync, no replay ended.
- The end of a replay did not see a sound that the shot decider had taken, until the decider ended its step. On a busy computer, a replay could end before its last shot was stored.

## What Changes
- The dataset camera starts with the first frame of the dataset (FR-DATA-009).
- `replay` counts skipped frames and fails when it finds one (A10).
- In a replay and in `record-raw --simulate`, the interval of the periodic writes starts at the end of a write (FR-DATA-009). A live session does not change.
- A sound counts as an open decision before it leaves the queue.
- The error of a replay that does not end tells what is left.

## Impact
Capability: data. Code: `session_actor/outbox.rs`, `audio.rs`, `recording.rs`, `sim/dataset.rs`, `sim/camera.rs`. The golden datasets do not change.
