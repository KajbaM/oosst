# Tasks

## 1. Reproduce and test first

- [ ] 1.1 Add the counts of design D5 to the replay output (one console line) without the exit status yet. Run `fr_data_009_replay_emits_the_shots_and_repeats_within_tolerance` 10 times under CPU load (for example `stress-ng --cpu <cores>` or a parallel `cargo build` of another worktree). Verify: write the counts of each failed run into the task notes; a failed run has dropped frames or timeout decisions.
- [ ] 1.2 Add the test hook `OOSST_REPLAY_VISION_DELAY_US` (design D6). Write the test `fr_data_009_replay_with_a_slow_pipeline_gives_the_same_decisions` in `crates/oosst-station/tests/replay.rs`: one replay without and one with a delay of 30 ms per frame; same shots and sound decisions within docs/19 §3.3; 0 dropped frames and 0 dropped audio samples. Verify: the test fails before 2.x.

## 2. Lossless replay

- [ ] 2.1 Lossless dataset camera (design D1): the dataset `FrameSource` reports that it is lossless, and the capture loop waits for space in the hand-off queue for such a source. Unit test: a lossless source and a slow consumer lose no frame; a normal source still drops the oldest and counts it (FR-DATA-009 "Live capture keeps drop-oldest"). Verify: `cargo test -p oosst-station`.
- [ ] 2.2 Dataset microphone waits for ring space (design D2). Unit test: the dataset microphone with a slow DSP consumer loses no sample; the real audio callback path still uses `force_push`. Verify: `cargo test -p oosst-station`.
- [ ] 2.3 Decision timeout on the data clock in a replay (design D3). Unit test of the decider: in replay mode, a wall clock after the timeout and a newest frame before it give no decision; after the last frame of the dataset, the wall clock applies. Verify: `cargo test -p oosst-station`.
- [ ] 2.4 End of the replay follows the data, with the safety limit (design D4). Verify: the test of 1.2 replays the whole dataset with the 30 ms delay, and the second replay has the shots after 10 s.
- [ ] 2.5 Exit status (design D5): `replay` exits with an error when frames, audio samples or forwarded samples were lost. Unit test of the exit decision: counts with a dropped frame, a dropped audio sample or a cursor jump give an error that names the counts; timeout decisions alone give no error. Verify: `cargo test -p oosst-station`.

## 3. Verification and documentation

- [ ] 3.1 Run the test of 1.2 and `fr_data_009_replay_emits_the_shots_and_repeats_within_tolerance` 10 times each under the CPU load of 1.1. Verify: 20 of 20 pass; write any actor wall-clock difference (design, Risks) into the task notes.
- [ ] 3.2 Run `cargo xtask golden`. Verify: `synthetic_ap10_steady` passes without a change of `expected.json`.
- [ ] 3.3 Update docs/14 rule A4 and docs/19 §3.2 (design D7), and the FR-DATA-009 entries in `openspec/GAPS.md` ("Flaky tests"). Verify: `cargo xtask links` and `openspec validate --all --strict` pass.
- [ ] 3.4 Run `cargo xtask ci`, `cargo xtask web`, and the full e2e suite. Verify: all pass, except the flakes that `openspec/GAPS.md` lists.

## Task notes

<!-- Counts of 1.1, actor differences of 3.1. -->

## Workflow follow-up

- After the merge, `ci-release-process` task 2.1 needs a pull request run with a green CI.
- `fr_cap_011` (simulator in real time, Windows) is not in this change (proposal, "Out of scope").
- Archive with `/opsx:archive`.
