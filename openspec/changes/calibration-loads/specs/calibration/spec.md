## MODIFIED Requirements

### Requirement: FR-CAL-002 Orientation settings, and a wizard that auto-detects sign errors
The orientation SHALL be `rotate` (0, 90, 180 or 270 degrees clockwise), `mirror_h` and `mirror_v`, applied to the raw pixels before the scale. Other rotations SHALL be refused. The orientation step of the wizard SHALL measure a move right and a move up, and SHALL propose the orientation that gives +x for right and +y for up.

Priority: M (Must) · Milestone: M6 · Ref: 10 §3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core orients the raw point (100, 50) of a 640×480 frame (`crates/oosst-core/src/geometry/mod.rs`, T6 to T8)
- **THEN** rotate 90 gives (429, 100) in a 480×640 frame, rotate 180 gives (539, 429) in a 640×480 frame, rotate 270 gives (50, 539) in a 480×640 frame, and rotate 45 is refused with `InvalidOrientation`

#### Scenario: Wizard detects a mirrored axis
- **WHEN** the simulated camera is mirrored horizontally and the user moves the muzzle to the right
- **THEN** the wizard detects that the aim point moves in -x and proposes mirror_h

#### Scenario: Wizard detects a rotation
- **WHEN** the simulated camera is rotated 90 degrees and the user moves the muzzle right, then up
- **THEN** the wizard proposes rotate 90 and the next check passes with +x then +y

#### Scenario: Station stores the orientation from now
- **WHEN** the station runs the orientation step on a mirrored simulated camera and the user accepts (`crates/oosst-station/tests/calibration_wizard.rs`)
- **THEN** the proposal is the scenario orientation with `up_ok` true and `right_ok` false, a version with reason `wizard` becomes current, and its version event has a time above 0

#### Scenario: Manual orientation change
- **WHEN** a client sends `PATCH /api/v1/calibration-profiles/current` with rotate 90 and roll 5° at 1 px/mm (`crates/oosst-station/src/ws_calibration_tests.rs`)
- **THEN** a `manual` version is stored, +10 px in u gives (10·sin 5°, 10·cos 5°) mm, rotate 45 or roll 45.5 is refused with 400, and a running session refuses the change with 409

#### Scenario: Preview follows the orientation
- **WHEN** the preview of a 640×480 frame has rotate 90 and roll 5° (`web/src/previewOrientation.test.ts`)
- **THEN** the CSS transform is `rotate(95deg) scale(0.75, 0.75)`, and mirror_h with rotate 180 gives `rotate(180deg) scale(-1, 1)`

#### Scenario: Field without its stored value
- **WHEN** Settings → Calibration opens, and the stored orientation (rotate 180, mirror_h) did not arrive yet (`web/src/viewLoads.test.tsx`)
- **THEN** the orientation and roll fields take no input, and they show rotate 180 and take input after the answer
