# Tasks

## 1. Format

- [x] 1.1 Add the frame record codec and the manifest and expected types (pure, in `oosst-core`) with round-trip tests. Verify: `cargo test -p oosst-core dataset`.
- [x] 1.2 Add FLAC write and read in the station (D2), or the WAV fallback with a docs/21 entry. Verify: a round-trip test of 48 kHz samples.

## 2. record-raw

- [x] 2.1 Add the raw taps with bounded queues and counters, the writer thread and the `record-raw` subcommand. Verify: an integration test records 3 s with `--simulate` and reads back every frame and the audio length.

## 3. replay

- [x] 3.1 Add the dataset source adapter and the `replay --emit` subcommand. Verify: an integration test replays the recording of 2.1 and emits the shots of the scenario.

## 4. Golden gate

- [x] 4.1 Add `cargo xtask golden` with the D5 comparison and run it from `cargo xtask ci`. Verify: a changed expected position fails the gate.
- [x] 4.2 Record `testdata/golden/synthetic_ap10_steady` with expected values from the scenario ground truth. Verify: `cargo xtask golden` passes.
  - Result (2026-12-01): the project owner approved the first dataset (AGENTS.md rule 7). `record-raw --duration 20 --simulate testdata/scenarios/golden_ap10_steady.json` recorded it; `expected.json` is the `truth.json` of the recording. `cargo xtask golden` passes (4 shots, 4 sound decisions).

## 5. Spec and docs

- [x] 5.1 Update docs/19 §3, `docs/dev/README.md` and AGENTS.md §7 commands; sync the FR-DATA-009 scenarios and lower `LIMIT`. Verify: `openspec validate --all --strict`, `cargo xtask links`.
