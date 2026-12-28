## ADDED Requirements

### Requirement: FR-REP-011 Comparison with international results in the share image
The share image SHALL be able to show one comparison of the session with a world record or a competition of the same discipline. The core SHALL calculate the place or the percent. A session with another number of shots SHALL be compared by its average, and the image SHALL say so. The comparison SHALL be off until the user selects it. The results SHALL have a public source and no athlete names.

Priority: C (Could) · Milestone: M8 · Ref: 11 §6.2, 13 §6.5

#### Scenario: Complete qualification
- **WHEN** a session of 60 shots of 10 m air pistol has 575 points, and the user selects "Paris 2024 Olympics, men's qualification"
- **THEN** the image shows "Place 14 of 34" "Total 575", and a scale with the labels "554", "average 572.6" and "584"

#### Scenario: Short training
- **WHEN** a session of 30 shots has 289 points, and the user selects the same competition
- **THEN** the image shows "Place 7 of 34" and "578 at this average over 60 shots"

#### Scenario: Record
- **WHEN** a session of 60 shots of 10 m air rifle has the total 600.0, and the user selects "World record, men (2023)"
- **THEN** the image shows "94.0 %" and "of the world record, men"

#### Scenario: Off at first
- **WHEN** the user opens the dialog for the first time
- **THEN** the image has no comparison, and after a selection the dialog has the same choice for the next image

#### Scenario: No comparison
- **WHEN** the session has fewer than 10 shots, or no result has its discipline
- **THEN** the choice "Comparison" is not available and says what it needs
