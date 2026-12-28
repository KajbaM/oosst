## MODIFIED Requirements

### Requirement: FR-REP-011 Comparison with international results in the share image
The share image SHALL be able to show one comparison of the session with a world record or a competition of the same discipline. The core SHALL calculate the place or the percent, and it SHALL select the strongest comparison on request. A session with another number of shots SHALL be compared by its average, and the image SHALL say so. The comparison SHALL be off at first. The results SHALL have a public source and no athlete names.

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

#### Scenario: Strongest comparison
- **WHEN** the user selects "Automatic: the strongest comparison", and the session has a score equal to or higher than 1 of 2 athletes of one competition and 2 of 3 athletes of another one
- **THEN** the image shows the place in the competition with 3 athletes

#### Scenario: Behind all athletes
- **WHEN** the user selects "Automatic: the strongest comparison", and each athlete of each competition has a higher score than the session
- **THEN** the image shows the record with the highest percent
