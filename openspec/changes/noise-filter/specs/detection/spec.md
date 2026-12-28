## ADDED Requirements

### Requirement: FR-DET-016 Noise filter in front of the detectors
The fused detector SHALL filter the search area with a symmetric kernel before all methods, as `detector.noise_filter` selects: `off`, `light`, `strong` or `auto` (default). `auto` SHALL measure the noise in the search area and SHALL leave an image with a noise σ of 4 levels unchanged. The filter SHALL use one frame only. The preview, the image quality and a recording SHALL use the frame without the filter.

Priority: M (Must) · Milestone: - · Ref: 08 §4.4

#### Scenario: Dim light
- **WHEN** 24 frames show a disc of 85 px with paper 110, black 30 and noise σ 25, or paper 70, black 30 and σ 15 (`crates/oosst-core/src/vision/denoise_tests.rs`)
- **THEN** `auto` gives an accepted detection in each frame with the Otsu and the adaptive threshold, with an RMS error below 0.3 px or 0.4 px, and without the filter the adaptive threshold accepts fewer than 12 of 24 frames of the second case

#### Scenario: Automatic selection
- **WHEN** the noise σ is 4, 11 and 25 levels
- **THEN** `auto` uses no filter, the light filter and the strong filter

#### Scenario: Setting on the Detection page
- **WHEN** the user opens Settings → Detection in the advanced mode and selects a noise filter (`web/src/settingsField.test.tsx`)
- **THEN** the form "Target search" sends `detector.noise_filter` to the station at once
