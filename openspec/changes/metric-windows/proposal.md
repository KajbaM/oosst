## Why

The project owner asked for optimization (2026-12-24). The core computes about 15 time windows for the metrics of one shot. Each window went through the complete trace and sorted all sample periods again. The Live view does this for each drawn frame, so a long aiming time made each frame slower. The statistics of a session made a new table of all metric rows for each series and each phase, so the work grew with the square of the number of shots. The extreme spread compared each shot with each other shot.

## What Changes

- The core computes the median sample period of a trace one time for a shot. Each window reads only its own samples and one sample on each side.
- The session statistics make the table of the metric rows one time.
- The extreme spread of the shots and of the average aiming points compares only the shots that can be an end of it.
- One function has the time weights of docs/11 §1. Before, four functions had a copy. The analysis of a stored shot trace also uses the shared gap limit now.
- The benchmark `metrics` also measures long inputs.

All values stay the same, bit for bit. A comparison of 300 random traces and 60 random sessions before and after the change found no difference.

Measured on the development computer (`cargo bench -p oosst-core --bench metrics`, median):

| Work | Before | After |
|---|---|---|
| Live metrics, trace of 60 s at 100 Hz (each drawn frame) | 523 µs | 94 µs |
| All metrics of one shot, trace of 60 s | 825 µs | 271 µs |
| All metrics of one shot, trace of 2 s | 184 µs | 117 µs |
| Centre metrics of one earlier shot | 44 µs | 18 µs |
| Statistics of 1000 shots with 100 series, shortest time of 60 runs | 23.4 ms | 7.0 ms |
| Statistics of 3000 shots, shortest time of 60 runs | 193 ms | 20 ms |

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-performance`: NFR-PERF-014 (new requirement).

## Impact

- `oosst-core`: `metrics/window.rs`, `metrics/hold.rs`, `metrics/release.rs`, `metrics/analyzers.rs`, `metrics.rs`, `session_stats.rs`, `group.rs` and `analysis.rs`. No change of a public function, a value or a data format.
- `docs/design/11` §1 and `docs/design/19` §2.7.
