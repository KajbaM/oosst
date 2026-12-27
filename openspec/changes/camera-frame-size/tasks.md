## 1. Implementation

- [x] 1.1 Image size in the scale of a version and in the settings file
- [x] 1.2 A scale of another image size is no scale (samples, session start, wizard)
- [x] 1.3 Readiness failures `scale_missing` and `target_size`
- [x] 1.4 Refusals: a version of another camera, a zero entry during the wizard
- [x] 1.5 The next phase ends the wizard
- [x] 1.6 "Lock scale" keeps the zero, and stored settings in the nudge pad and the Coach panel
- [x] 1.7 docs/10 §4.2, §8, §9, docs/16 §4.7a, docs/17, docs/21 §8, user documentation

## 2. Tests

- [x] 2.1 Core tests (`readiness.rs`, `wizard/tests.rs`)
- [x] 2.2 Station tests (`camera/aim.rs`, `ws_calibration_tests.rs`, `calibration_wizard.rs`)
- [x] 2.3 Web tests of the nudge pad and the Coach panel
