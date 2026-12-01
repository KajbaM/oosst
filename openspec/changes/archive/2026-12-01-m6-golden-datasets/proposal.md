# Proposal

## Why

FR-DATA-009 (Must, M6) asks for the `record-raw` and `replay` tools of docs/19 §3. Without them no golden dataset exists (`testdata/golden` is empty), so NFR-ACC-001 and the docs/19 §3.4 minimum set before 1.0 cannot be checked, and AGENTS.md rule 7 ("golden datasets are updated only through `oosst-station replay --emit`") has no tool.

## What Changes

- A dataset format module: the `frames.raw.zst` record codec and the `manifest.json` and `expected.json` types of docs/19 §3.1.
- `oosst-station record-raw --out <dir> --duration <s> [--simulate <scenario>]`: records the raw frames as captured and the audio, with the device and settings information.
- `oosst-station replay <dir> --emit <expected.json>`: plays a dataset through the normal station pipeline (a dataset source adapter, as the simulator is one) and writes the outputs.
- `cargo xtask golden`: replays each `testdata/golden/<name>` and compares the outputs with its `expected.json` within the docs/19 §3.3 tolerances. `cargo xtask ci` runs it.
- A first synthetic dataset recorded from the simulator. Its expected values come from the scenario ground truth (docs/19 §3.2).
- Concrete scenarios replace the placeholder of FR-DATA-009.

## Capabilities

### Modified Capabilities

- `data-storage`: FR-DATA-009.

## Impact

New station subcommands, a dataset source adapter, an xtask gate, new dependencies for FLAC (see design D2), `testdata/golden/`, docs/19 §3, the user and developer docs. Real-device datasets (NFR-ACC-001, docs/19 §3.4 items 4–8) need hardware and stay in `openspec/GAPS.md`.
