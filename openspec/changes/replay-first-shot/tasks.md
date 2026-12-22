# Tasks: replay-first-shot

- [x] 1.1 Add the test `fr_data_009_replay_with_late_audio_gives_the_same_decisions` (`crates/oosst-station/tests/replay.rs`). Before the change it gave the result of the Windows 10 VM: 3 shots, first event `not_aiming`, all counts 0.
- [x] 1.2 Turn the audio watchdog off for the dataset microphone.
- [x] 1.3 Add `Playback::frame_may_start` and `note_decided_until`, and wait in the dataset camera.
- [x] 1.4 Run the golden dataset with parallel replays and busy processors. Result on 2026-12-22: 30 of 30 correct (10 at a time, 44 busy loops on 22 processors).
- [x] 1.5 Update docs/19, `openspec/GAPS.md` and the delta spec.
