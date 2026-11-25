# Proposal

## Why

NFR-PERF-007 (open a 90-minute session in Replay ≤ 2 s) has the migration placeholder, and no test measured it.

## What Changes

- `nfr_perf_007_ninety_minute_session_opens_within_two_seconds` (`crates/oosst-station/src/history/tests.rs`) stores a session with 90 minutes of 100 Hz samples and 60 shots, then times the three history reads that Replay makes when it opens a session: the session detail, the shot rows with metrics, and the first shot with its trace. A debug build takes about 0.14 s.
- A concrete scenario replaces the placeholder. `LIMIT` in `xtask/src/placeholders.rs` goes down by 1.
- The browser render time is not part of the test.

## Capabilities

### Modified Capabilities

- `nfr-performance`: NFR-PERF-007.

## Impact

A test and `openspec/specs/nfr-performance/spec.md`.
