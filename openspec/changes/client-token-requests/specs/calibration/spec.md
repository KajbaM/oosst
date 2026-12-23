## MODIFIED Requirements

### Requirement: FR-CAL-012 Manual nudge (configurable step) and numeric zero entry
A nudge SHALL add step·dir to Z, with Up = (0, +step) and Right = (+step, 0), and a step from `calibration.nudge_step_mm` (0.1, 0.25, 0.5, 1 or 2; default 0.5). A numeric entry SHALL set Z within ±500 mm. Each change SHALL use the correction path with a scope, and in a camera session SHALL store a `nudge` or `manual` version.

Priority: M (Must) · Milestone: M5 · Ref: 10 §6.6 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the zero is (1, −1) mm (`crates/oosst-core/src/correction.rs`)
- **THEN** a nudge up of 0.5 mm gives (1, −0.5) mm, a nudge right of 2 mm gives (3, −1) mm, a step of 0.3 mm is refused with `InvalidStep`, the entry (−4, 2.5) mm is set, and an entry of 600 mm or NaN is refused with `InvalidCoordinate`

#### Scenario: Nudge creates a version
- **WHEN** the user nudges the zero by one step to the right
- **THEN** zero x increases by calibration.nudge_step_mm and a calibration version with reason nudge is stored

#### Scenario: Numeric entry creates a version
- **WHEN** the user enters the zero (1, −1) mm in a camera session (`crates/oosst-station/src/ws_calibration_tests.rs`)
- **THEN** a version with reason `manual` and zero (1, −1) mm becomes current

#### Scenario: Zero change scope
- **WHEN** a nudge up of 0.5 mm has scope `from_now`, and then a zero change moves the shot at (3, −1) mm with scope `session` (`crates/oosst-station/src/session_actor/tests.rs`)
- **THEN** the recorded shot keeps its position after the nudge and later aims move by 0.5 mm, and after the session change the shot is at (0, 0) mm with 109 tenths

#### Scenario: Nudge pad
- **WHEN** the user opens the nudge pad with `k`, nudges up, selects step 2 and scope `series`, presses Shift+ArrowRight and enters (−1.25, 3) mm (`web/e2e/ui.spec.ts`)
- **THEN** the current zero shows `0.00 / 0.50 mm`, then `2.00 / 0.50 mm`, then `-1.25 / 3.00 mm`, and the step is stored in `oosst.v1.view.calibration.nudge_step_mm`

#### Scenario: A paired browser reads the zero
- **WHEN** a paired browser opens the nudge pad during a camera session (`web/src/api.test.ts`)
- **THEN** the read of the current calibration version has the client token (FR-NET-003), as each request to the station, and the pad shows the zero of this version
