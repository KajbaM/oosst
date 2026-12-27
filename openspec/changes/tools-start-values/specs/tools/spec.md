## MODIFIED Requirements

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

#### Scenario: Group of another discipline
- **WHEN** the tool has the discipline 10 m Air Pistol, and the user takes the group of a 25 m Pistol session
- **THEN** the tool selects 25 m Pistol, and the clicks are for 25 m
