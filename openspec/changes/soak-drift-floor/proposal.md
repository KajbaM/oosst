# Proposal

## Why

The drift check of the soak (NFR-REL-002) requires that the aim latency p95 at the end is at most 1.1 × the p95 at 60 s. Since `aim-wake` the p95 is 2 to 3 ms. The 5 s samples of one run then move by 0.2 to 0.6 ms without a trend, and 1.1 × allows only 0.2 to 0.3 ms. In the twelve Nightly runs with `aim-wake` (2026-12-21 and 2026-12-22), the check failed in 5 of 24 soaks of 2 h with changes of 0.23 to 0.52 ms (for example Windows 2.33 → 2.56 ms, Linux 1.81 → 2.04 ms). All these soaks had 0 drops and a largest p95 far below the limit of NFR-LAT-001.

The project owner approved a floor of 1 ms on 2026-12-22.

## What Changes

- The drift check passes when the p95 at the end is at most the larger of 1.1 × the p95 at 60 s and the p95 at 60 s + 1 ms.
- The failure message shows the limit.

This is a weaker test tolerance, approved by the project owner (AGENTS.md workflow rule 6).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-reliability`: NFR-REL-002, the drift limit of the soak scenario.

## Impact

- `crates/oosst-station/tests/soak.rs`: `drift_limit_ms` and the test `nfr_rel_002_drift_limit_has_a_floor_of_1_ms`.
- `docs/design/19-testing-and-quality.md` §2.7, `openspec/GAPS.md`.
- A real accumulation still fails: the Linux failure of run 50844412283 (2.68 → 7.12 ms) is above the new limit (3.68 ms).
