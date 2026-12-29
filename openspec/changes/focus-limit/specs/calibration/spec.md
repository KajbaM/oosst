## MODIFIED Requirements

### Requirement: FR-CAL-003 Image-quality assistant
The station SHALL measure the tracked circle: the 10–90 % edge width (target < 4 % of the radius, at least 2 px), the contrast (median background − median black) / 255 (target > 0.35) and the blur at 50 mm/s for the exposure (target ≤ 0.1 mm). The wizard SHALL show these checks and the frame rate, with advice. The wizard and the camera preview SHALL show a focus bar with the best value.

Priority: S (Should) · Milestone: M6 · Ref: 10 §6.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core measures synthetic frames with a Gaussian edge blur σ of 0, 0.5, 0.7, 1.0 and 1.5 px (`crates/oosst-core/src/vision/quality.rs`)
- **THEN** each edge width is within 0.15 px of √((2.563 σ)² + 1.28²), paper 200 and black 25 give a contrast of 175 / 255 ± 0.02, and an exposure of 1500 µs gives a blur of 0.075 mm (pass) and 4000 µs gives 0.2 mm (fail)

#### Scenario: Station measurement
- **WHEN** a simulated camera session runs with an optical blur σ of 1.0 px and of 0.3 px (`crates/oosst-station/tests/image_quality.rs`)
- **THEN** the camera performance reports an edge width of 2.3 px to 3.4 px with `sharp` false and a contrast of 0.6 to 0.75, and with 0.3 px an edge width below 2 px with `sharp` true

#### Scenario: Wizard step
- **WHEN** the chained wizard reaches the image-quality step with the simulated camera (`web/e2e/wizard.spec.ts`)
- **THEN** the step lists the sharpness, contrast, motion blur and frame rate checks, and Accept passes the step without a parameter change (`crates/oosst-core/src/wizard/tests.rs`)

#### Scenario: Unknown exposure time
- **WHEN** the camera does not report its exposure time, as the simulated camera (`web/e2e/wizard.spec.ts`)
- **THEN** the motion blur check of the wizard shows "No value" and not "Fail", and the advice says that the camera does not report its exposure time

#### Scenario: Focus value far out of focus
- **WHEN** the core measures synthetic frames with a blur σ from 12 px to 0.3 px (`crates/oosst-core/src/vision/quality.rs`), and the simulated camera has a blur σ of 5 px with `gate.spike_filter` off (`crates/oosst-station/tests/image_quality.rs`)
- **THEN** each edge width is within 20 % of √((2.563 σ)² + 1.28²), the focus value rises with each step to the focus, and the camera reports a focus value of 7 % to 14 %

#### Scenario: Focus bar of the camera preview
- **WHEN** the user starts the preview in the Camera group with a sharp simulated camera, and the simulated shooter then lowers the pistol (`web/e2e/cameraPreview.spec.ts`)
- **THEN** the bar shows 64 % or more with "The image is sharp.", then the text says that the station does not find the black disc, and the best value stays until "Reset best"

#### Scenario: New start of the camera
- **WHEN** the capture of the camera ends and starts again, for example after "Stop preview" or a mode change (`crates/oosst-station/tests/image_quality.rs`, `web/src/FocusMeter.test.tsx`)
- **THEN** the performance answer of the ended capture has no image quality, and the bar starts without a best value; a failed read keeps the best value

#### Scenario: Ring lines of the target
- **WHEN** the core measures the black of the air rifle and the air pistol target with all its ring lines, with a radius of 30, 60 and 120 px and a blur σ from 9 px to 0.3 px (`crates/oosst-core/src/vision/quality.rs`)
- **THEN** the focus value rises with each step to the focus, and it is within 20 % of the value without ring lines

#### Scenario: Sharpness and resolution
- **WHEN** the core measures synthetic frames of a disc with a radius of 50, 100 and 170 px, with an edge blur σ of 1.2 % and of 2.5 % of the radius (`crates/oosst-core/src/vision/quality.rs`)
- **THEN** each frame with 1.2 % is sharp, and no frame with 2.5 % is sharp
