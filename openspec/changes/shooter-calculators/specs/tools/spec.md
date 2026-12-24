## ADDED Requirements

### Requirement: FR-TOOL-006 Lens comparison
The lens calculator SHALL show a table of usual focal lengths for the discipline, the practice distance and the camera. For each lens, it SHALL show the black diameter in px, the field of view in nominal mm, the distance that the aim can move while the whole black area stays in the image, and a result. It SHALL mark at most one lens as the first choice.

Priority: S (Should) · Milestone: M9 · Ref: 06 §3, 13 §9

#### Scenario: First choice for a camera
- **WHEN** the user selects 10 m Air Pistol at 10 m, a pixel pitch of 3 µm, an image of 1280 × 800 px and a wanted black Ø of 100 px
- **THEN** the table marks the 50 mm lens as the first choice, with a black Ø of 99 px, a field of view of 768 × 480 mm and a room of ±210 mm

#### Scenario: No lens fits
- **WHEN** no lens gives a recommended black Ø and lets the aim move by one black diameter
- **THEN** the table marks no lens as the first choice

#### Scenario: Use a lens of the table
- **WHEN** the user clicks a focal length in the table
- **THEN** the calculator uses this focal length and shows its black Ø

### Requirement: FR-TOOL-007 Distance for an existing card
The reduced-distance calculator SHALL calculate the practice distance for a card that the user has, from the measured black diameter. The user SHALL be able to use this distance in the calculator with one click.

Priority: S (Should) · Milestone: M9 · Ref: 10 §7, 13 §9

#### Scenario: Distance from the black diameter
- **WHEN** the user selects 10 m Air Pistol with an eye offset of 0.7 m and enters a measured black Ø of 31.7 mm
- **THEN** the tool shows a practice distance of 5.00 m

#### Scenario: Card without a practice distance
- **WHEN** the measured black Ø is larger than the black Ø of the official target, or too small for a distance of more than 0 m
- **THEN** the tool shows a message with the black Ø of the official target, and no distance

### Requirement: FR-TOOL-008 Sight adjustment calculator
The Tools view SHALL have a sight adjustment calculator. From the group centre, the movement of the impact for one click and the distance of this value, it SHALL calculate the number of clicks and their direction for both axes. The user SHALL be able to take the group centre from the last session. The tool SHALL keep the click values per client.

Priority: S (Should) · Milestone: M9 · Ref: 10 §7, 13 §9

#### Scenario: Clicks for a group
- **WHEN** the group centre is 8 mm left and 5 mm high at 10 m, and one click moves the impact by 1.5 mm at 10 m
- **THEN** the tool shows 5 clicks to the right and 3 clicks down

#### Scenario: Another distance
- **WHEN** the same group is on a 25 m target, and the click value stays 1.5 mm at 10 m
- **THEN** one click moves the impact by 3.75 mm, and the tool shows 2 clicks to the right and 1 click down

#### Scenario: Group of the last session
- **WHEN** the user clicks "Use the group of the last session"
- **THEN** the tool takes the centre of the result shots of the session, or tells that the session has no shots
