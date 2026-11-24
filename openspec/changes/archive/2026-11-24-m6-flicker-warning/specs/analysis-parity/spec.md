## MODIFIED Requirements

### Requirement: FR-PAR-011 Expose the camera's power-line-frequency control
The camera settings SHALL expose the power-line-frequency control of the camera. The station SHALL detect a brightness modulation of the frame means at 100 Hz or 120 Hz and SHALL warn when its amplitude is at least `ui.footer.flicker_warn_pct` (default 2 %) of the mean brightness.

Priority: S (Should) · Milestone: M6 · Ref: 06 §5.3 · Origin: `oosst-spec/docs/03-analysis-feature-set.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a simulated light modulates by 5 % at 120 Hz and a camera session runs at 100 fps (`crates/oosst-station/tests/flicker.rs`)
- **THEN** the camera performance reports `light_hz` 120, `alias_hz` 20 ± 0.5, an amplitude of 3 % to 6 % and `warn` true, and the readiness camera item is `warn`; with a steady light the report has `warn` false

#### Scenario: Aliases and hidden flicker
- **WHEN** the core detector gets 2 s of frame means (`crates/oosst-core/src/vision/flicker.rs`)
- **THEN** 5 % at 100 Hz seen at 90 fps gives the alias 10 Hz and 5.0 % ± 0.2 %, 3 % at 120 Hz at 250 fps gives 3.0 % ± 0.2 %, 100 Hz at 100 fps is not visible and does not warn, and less than 1 s or 32 frames gives no report

#### Scenario: Warning text
- **WHEN** the camera performance has a flicker warning (`web/e2e/live.spec.ts`, `web/src/readiness.test.ts`)
- **THEN** the camera page and the readiness checklist say "The light flickers at 100 Hz (4.2 % brightness change). Use flicker-free light, or set Power Line Frequency in the camera controls."

#### Scenario: Power-line-frequency control
- **WHEN** the user selects "60 Hz" for "Power Line Frequency" in the camera controls of the simulated camera (`web/e2e/devices.spec.ts`)
- **THEN** the station writes the control and reads the value back
