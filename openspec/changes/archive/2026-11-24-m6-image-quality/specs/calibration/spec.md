## MODIFIED Requirements

### Requirement: FR-CAL-003 Image-quality assistant
The station SHALL measure the tracked circle: the 10–90 % edge width (target below 2 px), the contrast (median background − median black) / 255 (target above 0.35) and the blur at 50 mm/s for the exposure (target 0.1 mm or less). The wizard image-quality step SHALL show these checks and the frame rate check, with advice.

Priority: S (Should) · Milestone: M6 · Ref: 10 §6.2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core measures synthetic frames with a Gaussian edge blur σ of 0, 0.5, 0.7, 1.0 and 1.5 px (`crates/oosst-core/src/vision/quality.rs`)
- **THEN** each edge width is within 0.15 px of √((2.563 σ)² + 1.28²), paper 200 and black 25 give a contrast of 175 / 255 ± 0.02, and an exposure of 1500 µs gives a blur of 0.075 mm (pass) and 4000 µs gives 0.2 mm (fail)

#### Scenario: Station measurement
- **WHEN** a simulated camera session runs with an optical blur σ of 1.0 px and of 0.3 px (`crates/oosst-station/tests/image_quality.rs`)
- **THEN** the camera performance reports an edge width of 2.3 px to 3.4 px with `sharp` false and a contrast of 0.6 to 0.75, and with 0.3 px an edge width below 2 px with `sharp` true

#### Scenario: Wizard step
- **WHEN** the chained wizard reaches the image-quality step with the simulated camera (`web/e2e/wizard.spec.ts`)
- **THEN** the step lists the sharpness, contrast, motion blur and frame rate checks, and Accept passes the step without a parameter change (`crates/oosst-core/src/wizard/tests.rs`)
