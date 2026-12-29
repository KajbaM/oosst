## ADDED Requirements

### Requirement: FR-DET-020 Detection in very dim light
When the noise level is at least 1/8 of the median grey level of the search area, `detector.noise_filter = auto` SHALL use at least the light filter. When a D2 result is weak and the disc contrast is at least 3.5 noise levels, D2 SHALL fit again with a minimum edge gradient of 0.1 of the contrast per px, if this is less than `d2.min_gradient`, and SHALL use the better result.

Priority: M (Must) · Milestone: - · Ref: 08 §4.2, §4.4

#### Scenario: Very dim target
- **WHEN** a 640×360 frame shows a disc with the paper level 20 or 28 and the black level 8 or 11, with noise σ 2 to 8, and the edge is sharp or has a blur of 1.5 px (`crates/oosst-core/src/vision/dim_light_tests.rs`)
- **THEN** track mode and the full-frame search accept the disc within 1.5 px in each frame, without a calibration

#### Scenario: Noise near the limit
- **WHEN** 40 frames show a disc with the paper level 20, and the noise has σ 4 and the grain of a camera that smooths its image
- **THEN** track mode accepts the disc in each frame
- **AND** with the paper level 18 and σ 4.5 it accepts the disc in at least 28 of 40 frames

#### Scenario: Dim wall without a target
- **WHEN** a frame shows only a wall with the level 15 to 50 and noise
- **THEN** no detection is accepted

#### Scenario: Automatic noise filter
- **WHEN** the noise σ is 6 levels, and the paper level is 110 or 35
- **THEN** `auto` uses no filter for the first image and the light filter for the second one
