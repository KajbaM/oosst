# Proposal

## Why

The soak test checks `camera.performance.pipeline_drops` at the end of the run. The soak scenario disconnects the camera at 120 s. When the camera connects again, the pipeline starts again and all its counters go back to zero (docs/17 §3.8). Thus the soak does not see the drops before the disconnect.

The Windows Nightly runs of 2026-12-22 show this fault. The load step of 120 s (two busy threads for each logical processor) logged 1, 4 and 4 pipeline drops at 60 s. At the end, `pipeline_drops` was 0, and the test passed. The 2 h soaks of the same runs had no drop at any 30 s sample, so their results stay valid.

A10 requires that each dropped frame is counted and visible. A count that a reconnect sets to zero does not obey this rule for a test that runs over a reconnect.

## What Changes

- `camera.performance` of `GET /api/v1/diagnostics` gets the new field `pipeline_drops_since_station_start`: the pipeline drops of all starts of the pipeline of this camera since the station started.
- `pipeline_drops` and the other counters do not change: they still go back to zero at a new start of the pipeline.
- The soak test checks `pipeline_drops_since_station_start`, and it fails when the field is missing.

No limit of a test changes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-reliability`: NFR-REL-002 checks the drops of all pipeline starts.
- `nfr-performance`: NFR-PERF-001 checks the drops of all pipeline starts.

## Impact

- `crates/oosst-station/src/camera.rs`: the new counter and field.
- `crates/oosst-station/tests/soak.rs`: the drop check.
- `docs/design/17-api-and-protocol.md` §3.8: the new field.
- The UI does not show the new field. The diagnostics export contains it.
