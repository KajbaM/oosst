# Proposal

## Why

`cargo xtask bench` fails on some Nightly runners, but the vision code did not become slower. The gate scales each docs/08 §9 budget by the calibration factor f = t_calib / T_ref. The ratio of a stage to the calibration kernel changes with the CPU type, so the gate passes or fails by the runner CPU (openspec/GAPS.md, NFR-PERF-002).

The p50 of each stage, as a part of its scaled budget, in the 13 Nightly runs from 2026-12-09 to 2026-12-16 that ran the bench:

| Runner CPU | Runs | Largest p50 / scaled budget | Stage |
|---|---|---|---|
| AMD EPYC 7763 | 6 | 0.983 | `track_detection` |
| AMD EPYC 9V74 | 4 | 1.039 | `track_detection` |
| AMD EPYC 9V45 | 2 | 1.136 | `track_detection` |
| Intel Xeon Platinum 8573C | 1 | 1.135 | `luma_mjpeg` |

- The p95 of each stage is at most 0.673 of its scaled budget in all these runs.
- The gate finds a regression of the vision code. It does not guard a product limit: at 250 fps a frame has 4000 µs, and `track_detection` uses about 420 µs of it on the slowest runner.

The project owner chose a margin of 15 % on the p50 check on 2026-12-17.

## What Changes

- `cargo xtask bench` allows the p50 of each stage up to 15 % above its scaled budget (`P50_MARGIN_PERCENT` in `xtask/src/bench.rs`). The p95 check keeps no margin.
- NFR-PERF-002 states the margin. docs/08 §9 and docs/19 §2.7 give the reason.
- The NFR-PERF-002 entry goes out of `openspec/GAPS.md`. The measurement of T_ref on the reference laptop stays open as docs/21 A-PERF-1.
- Requirement ids: NFR-PERF-002 (changed).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-performance`: NFR-PERF-002 gets the 15 % margin on the p50 check.
