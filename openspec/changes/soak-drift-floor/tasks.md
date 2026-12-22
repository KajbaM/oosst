## 1. Drift limit

- [x] 1.1 Add `drift_limit_ms` to the soak test, with the test `nfr_rel_002_drift_limit_has_a_floor_of_1_ms`.
- [x] 1.2 Update docs/19 §2.7, the NFR-REL-002 delta and `openspec/GAPS.md`.

## 2. Verification

- [x] 2.1 Run `cargo xtask ci` and `openspec validate --all --strict`.
