## 1. Implementation

- [x] 1.1 Trigger outcome of a step and the snapshot of the scale lock in the core
- [x] 1.2 Audio gates, accept and store in the station, field `trigger` in the wizard state
- [x] 1.3 Instruction, reason and new version on the wizard page
- [x] 1.4 docs/10 §6, docs/13 §7.5, docs/17 §4.3, user documentation

## 2. Tests

- [x] 2.1 Core tests (`crates/oosst-core/src/wizard/tests_trigger.rs`)
- [x] 2.2 Station test with a simulated shot sound (`crates/oosst-station/tests/calibration_wizard.rs`)
- [x] 2.3 Browser test (`web/e2e/wizard.spec.ts`)
- [ ] 2.4 Wizard with a real gun, camera and microphone (project owner)
