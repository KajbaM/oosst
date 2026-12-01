# Design

## Context

docs/19 §3 defines the dataset folder, `record-raw` and `replay --emit`, and approval testing. The station already has a simulator source (`--simulate`) that feeds generated frames and audio into the real pipeline (FR-CAP-011). The architecture rules apply: the capture and audio threads never write files (A4), raw data is recorded and everything else is derived (A9), and every drop is counted (A10).

## Decisions

### D1 Format

The folder follows docs/19 §3.1 exactly: `manifest.json`, `frames.raw.zst` (zstd stream of little-endian records `{i64 t_us, u64 seq, u32 w, u32 h, u8 fmt, u32 exposure_us, u32 len, u8[len] bytes}`), `audio.flac` and `expected.json`. The record codec is a pure function pair in `oosst-core` (no I/O); the station does the file and zstd work. `manifest.json` has `schema: "oosst.dataset.v1"` (A12).

### D2 FLAC

Audio is FLAC as docs/19 §3.1 says. The station adds a pure-Rust encoder and decoder crate with a licence of the `deny.toml` allow list. If no such crate passes `cargo deny`, the fallback is uncompressed WAV with a `docs/21` entry and an owner question; the manifest names the audio file, so the reader accepts both.

### D3 record-raw

`record-raw` opens the selected devices (or the simulated devices with `--simulate`) through the normal capture code. The camera capture thread and the audio callback push copies of the raw frames and periods into bounded queues (drop-oldest plus a counter, A4/A10). A writer thread encodes and writes them. The manifest stores the device identity, the mode, the controls, the calibration of the equipment and target, the scenario path for a synthetic recording, and the drop counters. A recording with drops is marked `complete: false`.

### D4 replay

A dataset source adapter plays the frames and the audio at their recorded times, in real time, into the same camera pipeline and audio service that live sessions use (A2: one implementation). `replay` starts a headless station on a loopback port, creates a camera session with the target and calibration of the manifest, waits until the dataset ends plus the follow-through window, and writes `expected.json`: shots (`t_us`, `x_mm`, `y_mm`, `score_tenths`), sound decisions (`t_us`, `accepted`, `reason`), the episode count, summary metrics, the core version and the docs/19 §3.3 tolerances. Real-time play keeps the timing rules of the live pipeline; datasets for CI stay short (≤ 20 s).

### D5 Golden gate

`cargo xtask golden` replays each dataset and compares: shot count exact, shot time ±0.5 ms, position ±0.05 mm (synthetic) or ±0.1 mm (real), score exact unless the position is within the tolerance of a 0.1 boundary, sound decisions exact. `cargo xtask ci` runs it in release mode when `testdata/golden` has a dataset. A dataset changes only through `replay --emit` with a human approval in the pull request (AGENTS.md rule 7).

### D6 First dataset

`testdata/golden/synthetic_ap10_steady/` is recorded with `record-raw --simulate` from a short scenario (AP target; 4 shots in 20 s, see the 2026-12-01 note). Its `expected.json` comes from the scenario ground truth (`/api/v1/simulator/truth`), not from the implementation (docs/19 §3.2).

## Risks

- Real-time replay makes the gate slow; keep CI datasets short.
- Thread scheduling can change a borderline decision; the tolerances of docs/19 §3.3 absorb timing noise, and a flaky dataset goes to `openspec/GAPS.md` "Flaky tests".

## Notes

- 2026-11-24: D2 uses `flacenc` 0.5 (no default features) and `claxon` 0.4, both Apache-2.0; `cargo deny check` passes. The WAV fallback is not needed.
- 2026-11-24 (slice 3.1): the dataset source is a playback mode of the simulated devices (`sim/dataset.rs`), so replay uses the simulator plumbing for the session clock and the calibration. A synthetic recording keeps its scenario JSON in `manifest.scenario`; replay takes the scale and the camera geometry from it. A real recording gives the scale and the roll of `manifest.calibration`; the zero of a real calibration is not applied yet. Two replays of one dataset agree within the docs/19 §3.3 tolerances (`crates/oosst-station/tests/replay.rs`).
- 2026-11-24 (slice 4.1): `cargo xtask golden` replays each dataset and calls `oosst_core::dataset::compare`; `cargo xtask ci` runs it (no dataset yet). `record-raw --simulate` writes `truth.json` from the scenario ground truth. The audio start is mapped from the audio service clock to the session clock. Task 4.2 waits for the owner approval of the first dataset (AGENTS.md rule 7).
- 2026-11-24 (fix): the recorded frame times counted from the camera pipeline start, not the session origin (about 10 ms apart), so replay positions were 0.35 mm off the truth. The tap keeps the pipeline origin and the writer moves the frames to the session clock; the replay test now compares the full ground truth with `compare`.
- 2026-12-01 (task 4.2): the dataset uses `testdata/scenarios/golden_ap10_steady.json`. The scenario has no sensor noise (`noise_sigma` 0): with noise 3, zstd cannot compress the frames, and 20 s of 640×480 frames are 367 MB. Without noise, the frames are 5.8 MB. A re-arm needs more than `trace.outside_hold_ms` off the target, so 20 s hold 4 shots, not 10. The shorter dataset keeps the CI time low (docs/19 §3: datasets for CI stay ≤ 20 s).
