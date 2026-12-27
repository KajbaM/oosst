## ADDED Requirements

### Requirement: FR-LIVE-010 Sighter mark on the target
The target SHALL show a triangle in its top right corner while the next shot is a sighter. For a recorded shot, the target SHALL show the triangle when the selected shot is a sighter. The triangle SHALL invert the colour of the face below it. The name of the target for a screen reader SHALL tell the state.

Priority: S (Should) · Milestone: M8 · Ref: 13 §10.1

#### Scenario: Mark in the Live view
- **WHEN** a free training session starts with sighters, and the user then switches the sighters off
- **THEN** the target shows the triangle, and then it does not

#### Scenario: Contrast on the paper and on the black
- **WHEN** the top right corner of the view is on the paper, and the user then zooms until it is on the black
- **THEN** the triangle is dark on the paper and light on the black

#### Scenario: Recorded shot
- **WHEN** the user selects a sighter in History, and then a practice shot
- **THEN** the target shows the triangle for the sighter only
