# Proposal: planned-routes

## Why

docs/17 §4.10 has three read routes that the station did not have: a range of live samples, a range of stored samples, and the statistics of a part of a session. A client could read a time range only as storage chunks, and it had to calculate the statistics of a series or a phase itself.

## What Changes

- `GET /api/v1/live/aim?epoch=&from_seq=&to_seq=` gives live samples from the memory of the hub as `aim` batches. A range that is not in the buffer gets 410 `gone`.
- `GET /api/v1/sessions/{id}/aim?t_from_us=&t_to_us=` gives the stored samples of a time range as 20-byte live records.
- `GET /api/v1/sessions/{id}/stats?scope=&kinds=&control_ms=` gives the statistics of a session, a series or a phase. The core calculates them (A2).

## Capabilities

### Modified Capabilities

- `network`: FR-NET-008.

## Impact

- Code: `ranges_api.rs`, `hub_aim_range.rs`, `history/ranges.rs`, and `shots_of_series` in the core. No stored data and no message changes.
- Documents: docs/17 §4.5, §4.6 and §4.10, `openspec/GAPS.md`.
- The routes that create, change and delete a calibration profile stay in the list of planned routes.
