## ADDED Requirements

### Requirement: FR-DET-018 Selection of the disc among other objects
The full-frame search in two steps (FR-DET-015) SHALL order the possible discs by their shape and contrast, with more weight for the shape. It SHALL also search below a second threshold that divides the darker class. A result that the tracker gates refuse SHALL come after each result that they accept.

Priority: M (Must) · Milestone: - · Ref: 08 §3

#### Scenario: Round objects in the room
- **WHEN** a 1920×1080 frame shows the disc on a card and 8 dark objects with an axis ratio of 0.75 to 0.92, on a wall that is as bright as the paper (`crates/oosst-core/src/vision/search_clutter_tests.rs`)
- **THEN** the first result is the disc within 1 px, with and without a locked scale

#### Scenario: Wall brighter than the paper
- **WHEN** the wall has the level 160 and the paper has the level 110
- **THEN** the first result is the disc, and not the card

#### Scenario: Object that the gate refuses
- **WHEN** the scale is locked, and a round object with the highest contrast has a radius that is 21.5 % too large
- **THEN** the first result is the disc

#### Scenario: Card and disc with the same centre
- **WHEN** the wall has the level 200, the paper 58 and the black 22, so the card and its disc are one dark object below the first threshold (`crates/oosst-core/src/vision/search_threshold_tests.rs`)
- **THEN** the first result has the radius of the disc within 0.5 px
