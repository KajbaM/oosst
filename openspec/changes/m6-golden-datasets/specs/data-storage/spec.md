## MODIFIED Requirements

### Requirement: FR-DATA-009 record-raw and replay tools for datasets
`oosst-station record-raw` SHALL record the raw frames as captured and the audio, with the device, mode, controls and calibration, into a docs/19 §3.1 dataset folder without blocking the capture threads. `oosst-station replay --emit` SHALL play a dataset through the live pipeline and write the shots, sound decisions and metrics.

Priority: M (Must) · Milestone: M6 · Ref: 19 §3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** `record-raw --simulate <scenario> --duration 3 --out <dir>` runs
- **THEN** the folder has `manifest.json` with `schema` `oosst.dataset.v1` and `complete` true, `frames.raw.zst` with one record per delivered frame, and the audio of 3 s

#### Scenario: Replay emits the outputs
- **WHEN** `replay <dir> --emit expected.json` plays a synthetic recording
- **THEN** `expected.json` has the shots of the scenario within the docs/19 §3.3 tolerances, the sound decisions and the core version

#### Scenario: Golden gate
- **WHEN** `cargo xtask golden` replays `testdata/golden/<name>` and a shot position differs from `expected.json` by more than the tolerance
- **THEN** the gate fails and names the dataset and the shot
