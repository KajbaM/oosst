## Why

The project owner asked for optimization (2026-12-24). A read of the samples of one shot used only an upper limit for the start time of a chunk. SQLite thus read all sample chunks from the start of the session to the shot. The metrics of all shots, the traces, the episodes, the recompute job and the shot delay do such a read for each shot or episode, so the work grew with the square of the length of the session.

## What Changes

- A reader of many time ranges reads the times of all chunks one time. For each range, it then reads only the chunks from the first to the last one that overlap the range, by the primary key.
- All values stay the same. The database schema and the data formats do not change.

A lower limit from the start of the range is not correct. An imported session can have a chunk that is longer than the target, because the import does not check it. The start times of the chunks also go back after a camera frame with a wrong time stamp. The new reader needs no rule for the length or the order of the chunks.

Measured on the development computer with the station code (`nfr_perf_017_reads_of_a_long_session`, release build, library in memory, median of three reads, two runs of each build in turns with other work on the computer):

| Session with 1000 shots in 2 hours | Before | After |
|---|---|---|
| Metrics of all shots | 2409 and 3067 ms | 285 and 244 ms |
| Traces of the last 200 shots | 811 and 1123 ms | 84 and 122 ms |
| Episodes, 100 without a shot | 304 and 358 ms | 56 and 59 ms |
| Recompute | 3574 and 2132 ms | 600 and 522 ms |
| Last shot | 30 and 30 ms | 37 and 26 ms |

With 250 shots in 30 minutes, the metrics of all shots need 45 and 51 ms. Before, they needed 91 and 282 ms. The read of one shot does not become faster: it needs the times of all chunks one time, as before.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-performance`: NFR-PERF-017 (new requirement).

## Impact

- `oosst-station`: `history/aim.rs`, `history/mod.rs`, `history/query.rs`, `history/recompute.rs` and `history/delay.rs`.
- `docs/design/16` §5.1.
