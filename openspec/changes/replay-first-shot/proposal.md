# Proposal: replay-first-shot

## Why

A replay must depend only on the dataset (FR-DATA-009). The golden dataset gave 3 shots where 4 are expected once in the Windows 10 VM: the first sound got `not_aiming`, and all loss counts were 0. The cause: the dataset camera did not wait for the audio. When the audio starts late, the frames run ahead. The frame history holds 512 frames (5.1 s at 100 fps), so the frames of the first shot are gone when the decision reads them. A second defect has the same trigger: after 500 ms without audio, the audio watchdog started the dataset microphone again, and the audio of the pause was lost.

## What Changes

- The dataset camera of `replay` waits when a frame is more than 1 s ahead of the decided audio.
- The audio watchdog does not apply to the dataset microphone of `replay`. It did not apply in record mode before.
- The test hook `OOSST_REPLAY_AUDIO_DELAY_US` makes the dataset microphone start late.

## Capabilities

### Modified Capabilities

- `data-storage`: FR-DATA-009.

## Impact

- `crates/oosst-station/src/sim/dataset.rs`, `sim/camera.rs`, `sim/microphone.rs`, `shot_decision.rs`, `audio.rs`, `recording.rs`.
- docs/19 §3.2, `openspec/GAPS.md` (the entry of the golden dataset is removed).
- A live session does not change (A4).
