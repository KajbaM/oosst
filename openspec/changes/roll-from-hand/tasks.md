## 1. Implementation

- [x] 1.1 Roll step without a still gun (`crates/oosst-core/src/wizard/roll.rs`)
- [x] 1.2 Manual orientation and roll during a session (`crates/oosst-station/src/calibration_api.rs`)
- [x] 1.3 Refused change below the fields, new instructions of the wizard
- [x] 1.4 docs/10 §6.4 and §8, docs/17 §4.3, user documentation

## 2. Tests

- [x] 2.1 Sway of a free hand, a hold, one move, and a correct sweep after a wrong one (`crates/oosst-core/src/wizard/tests.rs`)
- [x] 2.2 Manual change during a session (`crates/oosst-station/src/ws_calibration_tests.rs`, `web/e2e/orientation.spec.ts`)
- [ ] 2.3 Roll step with a real camera and a gun in the hand (project owner)
