## MODIFIED Requirements

### Requirement: FR-DATA-009 record-raw and replay tools for datasets
`record-raw` SHALL record frames, audio, device, mode, controls and calibration into a dataset (docs/19 §3.1). It SHALL not block the capture of a real camera, and with `--simulate` it SHALL lose no data. `replay --emit` SHALL play a dataset through the live pipeline and write shots, decisions and metrics. A replay SHALL drop no data, SHALL not depend on CPU load, and SHALL fail on lost data.

Priority: M (Must) · Milestone: M6 · Ref: 19 §3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** `record-raw --simulate <scenario> --duration 3 --out <dir>` runs (`crates/oosst-station/tests/record_raw.rs`)
- **THEN** the folder has `manifest.json` with `schema` `oosst.dataset.v1` and `complete` true, `frames.raw.zst` with 250 to 320 records in time order at 100 fps, and 2.5 s to 3.3 s of audio

#### Scenario: Replay emits the outputs
- **WHEN** `replay <dir> --emit expected.json` plays a 15 s synthetic recording twice (`crates/oosst-station/tests/replay.rs`)
- **THEN** each `expected.json` has the shots of the scenario ground truth (`truth.json`) within the docs/19 §3.3 tolerances, the sound decisions and the core version, and the two replays agree within the same tolerances

#### Scenario: Golden gate
- **WHEN** `oosst_core::dataset::compare` checks a replay against `expected.json` (`crates/oosst-core/src/dataset.rs`), and `cargo xtask golden` replays each `testdata/golden/<name>`
- **THEN** a time more than 500 µs off, a position more than the tolerance off, a score off by more than 1 tenth near a 0.1 boundary (exact elsewhere), or other sound decisions each give a difference that names the shot, and the gate fails with the dataset name

#### Scenario: Replay with a slow pipeline
- **WHEN** a dataset is replayed once without a delay and once with a vision delay of 30 ms per frame in replay mode (`OOSST_REPLAY_VISION_DELAY_US=30000`)
- **THEN** both replays have the same shots and the same sound decisions within the docs/19 §3.3 tolerances, and both report 0 dropped frames and 0 dropped audio samples

#### Scenario: Decision timeout on the data clock
- **WHEN** the newest processed frame of a replay is before the decision timeout of a sound candidate, and the wall clock is after it
- **THEN** the decision waits for the next frame, and the decision is not forced by the timeout

#### Scenario: Replay that drops data fails
- **WHEN** a replay skips a frame of the dataset, or it drops a frame or an audio sample
- **THEN** `replay` writes the number of skipped frames, dropped frames, dropped audio samples and timeout decisions, and it exits with an error

#### Scenario: Live capture keeps drop-oldest
- **WHEN** a camera session runs with a real camera, or a live session runs with the simulator, and the vision worker is late
- **THEN** the capture thread does not wait: it drops the oldest frame and counts it in `pipeline_drops` (A4)

#### Scenario: Simulated recording with a slow pipeline
- **WHEN** `record-raw --simulate` records a 15 s scenario with a vision delay of 30 ms per frame (`OOSST_REPLAY_VISION_DELAY_US=30000`, `crates/oosst-station/tests/record_raw.rs`)
- **THEN** the manifest has `complete` true, the dataset has each frame of the scenario that the scenario does not drop itself (`camera.drop_probability`), the frames and the audio cover the same time window with the full duration (1501 frames at 100 fps and 720 000 samples at 48 kHz), the simulated camera reports 0 late frames, and a replay of the dataset gives the shots of `truth.json` within the docs/19 §3.3 tolerances

#### Scenario: Simulated recording that hits the safety limit
- **WHEN** a lossless recording does not reach the end of its duration within 10 × the duration plus 30 s
- **THEN** `record-raw` ends the recording, writes `complete` false with the reason in the manifest, and exits with an error

#### Scenario: A dataset run does not change the data of the user
- **WHEN** `record-raw --simulate` and `replay` run without the `OOSST_*_PATH` overrides (`crates/oosst-station/tests/locations.rs`)
- **THEN** the settings folder and the library folder of the user do not change, the station uses the default settings, and it deletes its temporary folder at the end

#### Scenario: Replay with late audio
- **WHEN** the audio of a replay starts 6 s late, longer than the frame history (`OOSST_REPLAY_AUDIO_DELAY_US=6000000`, `crates/oosst-station/tests/replay.rs`)
- **THEN** the dataset camera waits for the audio, the microphone is not reported as lost, and the shots and the sound decisions are the same as in `expected.json`

#### Scenario: Synthetic golden datasets
- **WHEN** `cargo xtask golden` replays `synthetic_ap10_edge` (partial target, spikes, lost frames) and `synthetic_ap10_neighbour` (neighbour shots, handling noise)
- **THEN** the replay gives the 4 and 5 shots of the scenario ground truth within the docs/19 §3.3 tolerances, no spike moves a shot, and each other sound is rejected with its reason

#### Scenario: Replay that is late at its start
- **WHEN** a session of a replay reads its first samples, and the replay is 5 s behind the clock of the computer (`crates/oosst-station/src/camera/platform/tests.rs`)
- **THEN** the session gets each sample from the first one; with a live source, it gets only the samples of the last `trace.gap_break_ms`

#### Scenario: Replay with a slow disk
- **WHEN** the library of a replay needs longer for a write than the interval of the periodic writes, for example 1 s (`crates/oosst-station/src/session_actor/tests_outbox.rs`)
- **THEN** the session actor runs the commands of a full interval between two writes, and the replay ends with the shots and the sound decisions of `expected.json`

#### Scenario: First frame of a replay
- **WHEN** the station needs some seconds for its start before a replay, for example with a slow disk (`crates/oosst-station/src/sim/camera.rs`)
- **THEN** the dataset camera starts with the first frame of the dataset, and a camera that opens again goes on after its last frame

#### Scenario: End of a replay during a decision
- **WHEN** the shot decider took the last sound of a replay, and the decision or its write is not complete (`crates/oosst-station/src/audio_tests.rs`)
- **THEN** the replay does not end

#### Scenario: Replay that does not end
- **WHEN** a replay is not complete at its safety limit
- **THEN** the error gives the time of the frames and of the audio that are left, and the number of sounds without a decision

#### Scenario: Replay with a slow input loop
- **WHEN** the input loop of a replay waits longer than the frame history holds, for example because each sync of the disk needs 3 s (`crates/oosst-station/src/camera/capture_tests.rs`)
- **THEN** the vision thread waits for the input loop, the session gets each sample, and the replay reports 0 cursor jumps
