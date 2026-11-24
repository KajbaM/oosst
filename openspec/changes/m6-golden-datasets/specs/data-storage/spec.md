## MODIFIED Requirements

### Requirement: FR-DATA-009 record-raw and replay tools for datasets
`oosst-station record-raw` SHALL record the raw frames as captured and the audio, with the device, mode, controls and calibration, into a docs/19 §3.1 dataset folder without blocking the capture threads. `oosst-station replay --emit` SHALL play a dataset through the live pipeline and write the shots, sound decisions and metrics.

Priority: M (Must) · Milestone: M6 · Ref: 19 §3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** `record-raw --simulate <scenario> --duration 3 --out <dir>` runs (`crates/oosst-station/tests/record_raw.rs`)
- **THEN** the folder has `manifest.json` with `schema` `oosst.dataset.v1` and `complete` true, `frames.raw.zst` with 250 to 320 records in time order at 100 fps, and 2.5 s to 3.3 s of audio

#### Scenario: Replay emits the outputs
- **WHEN** `replay <dir> --emit expected.json` plays a 15 s synthetic recording twice (`crates/oosst-station/tests/replay.rs`)
- **THEN** each `expected.json` has the shots of the scenario ground truth (`truth.json`) within the docs/19 §3.3 tolerances, the sound decisions and the core version, and the two replays agree within the same tolerances

#### Scenario: Golden gate
- **WHEN** `oosst_core::dataset::compare` checks a replay against `expected.json` (`crates/oosst-core/src/dataset.rs`), and `cargo xtask golden` replays each `testdata/golden/<name>`
- **THEN** a time more than 500 µs off, a position more than the tolerance off, a score off by more than 1 tenth near a 0.1 boundary (exact elsewhere), or other sound decisions each give a difference that names the shot, and the gate fails with the dataset name
