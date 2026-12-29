## ADDED Requirements

### Requirement: FR-DET-021 Large disc with a soft edge
When a D2 result is weak, the disc radius is at least 56 px and the edge is not sharp, D2 SHALL fit again on an image in which each pixel is the mean of a block of pixels and the radius is at least 28 px. D2 SHALL use the better result. It SHALL use the second result only when its RMS residual is at most 2.5 % of the radius.

Priority: M (Must) · Milestone: - · Ref: 08 §4.2

#### Scenario: More pixels
- **WHEN** a frame shows a disc with the paper level 60, the black level 18, noise σ 4 and an edge blur of 5 % of the radius, and the radius is 40, 80, 120 or 170 px (`crates/oosst-core/src/vision/soft_edge_tests.rs`)
- **THEN** track mode accepts the disc within 1 % of the radius, without a calibration

#### Scenario: Camera out of focus
- **WHEN** a disc with a radius of 170 px, the paper level 200 and the black level 40 has an edge blur of 18 % of the radius
- **THEN** track mode accepts the disc within 1 % of the radius

#### Scenario: Soft shadow
- **WHEN** a dark ellipse has a soft edge and an axis ratio of 0.7 to 0.88
- **THEN** track mode does not accept it
