# Tasks: robust-detection

## 1. Core

- [x] 1.1 D2: free fit first, shape allowance, confidence that scales with the radius (FR-DET-002)
- [x] 1.2 Cascade: cross-check with D1; size score (FR-DET-005, FR-DET-006)
- [x] 1.3 Defaults, schema and appendix A (FR-DET-008)
- [x] 1.4 `robustness_tests.rs`

## 2. Size limits and warnings

- [x] 2.1 Minimum of 60 px only: scale lock, wizard, lens calculator (NFR-ACC-003, FR-TOOL-004)
- [x] 2.2 `quality` in the detection answer; the warnings use `gate.min_confidence`

## 3. Settings view

- [x] 3.1 No tab for a group without visible content in the simple mode (FR-UI-008)

## 4. Verification

- [ ] 4.1 `cargo xtask ci`, web tests, e2e tests, benchmark
- [ ] 4.2 Test with the owner's camera and target
