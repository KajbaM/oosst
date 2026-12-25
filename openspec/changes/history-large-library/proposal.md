## Why

The project owner asked for a check of each function for speed (2026-12-24). A test library with 500 sessions and 30 000 shots (3.8 GB) showed two slow parts of History:

- The session list and the progress data each needed about 2.3 s. The station parsed all stored texts of all sessions with all sounds, phases and shot metrics, but the list shows only some totals.
- Two tables, `attachment` and `stream`, had no index for the session. The deletion of a session, and the counts of the metadata, read these tables completely. With a cold disk cache, this took about 1.4 s on an SSD. The deletion runs in the thread that also stores the shots.

The check also found a defect in the text filter of the session list: `%` and `_` in the search text matched any characters.

## What Changes

- The list and the progress data read the sessions one at a time, and they do not build the parts that they do not use.
- The shot, the metrics, the traces and the statistics use the stored session without a second JSON conversion.
- Schema version 14 adds an index for the session to `attachment` and `stream`. The migration changes no data.
- The text filter `q` of `GET /api/v1/sessions` finds `%`, `_` and `\` as normal characters.

With the change, the list needs 0.26 s and the progress data 0.68 s in the same library (median of three reads, release build, warm disk cache). With a cold disk cache, the counts of the metadata need less than 10 ms and the deletion about 0.1 s.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-performance`: new requirement NFR-PERF-013.
- `network`: FR-NET-008 has a scenario for the text filter.

## Impact

- `oosst-station`: `history/`. An earlier version of OOSST cannot open a library of version 14.
- `docs/design/16` §4.7a and §5.
