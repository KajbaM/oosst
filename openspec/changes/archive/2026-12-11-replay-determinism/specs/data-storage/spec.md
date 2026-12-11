## MODIFIED Requirements

### Requirement: FR-DATA-009 record-raw and replay tools for datasets
`oosst-station record-raw` SHALL record the raw frames as captured and the audio, with the device, mode, controls and calibration, into a docs/19 §3.1 dataset folder without blocking the capture threads. `oosst-station replay --emit` SHALL play a dataset through the live pipeline and write the shots, sound decisions and metrics. In a replay, the pipeline SHALL NOT drop a frame or an audio sample, and the shot decisions SHALL NOT depend on the CPU load. A replay that drops data SHALL fail and SHALL name the counts.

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
- **WHEN** a replay drops a frame or an audio sample
- **THEN** `replay` writes the number of dropped frames, dropped audio samples and timeout decisions, and it exits with an error

#### Scenario: Live capture keeps drop-oldest
- **WHEN** a camera session runs with a real camera or the simulator, and the vision worker is late
- **THEN** the capture thread does not wait: it drops the oldest frame and counts it in `pipeline_drops` (A4)

