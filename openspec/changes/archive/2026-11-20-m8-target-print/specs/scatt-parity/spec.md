## ADDED Requirements

### Requirement: FR-PAR-010 Target print option "plain black disc" (no ring lines or numbers…
The target print tool SHALL have the style "plain black disc". In this style the black area is one solid disc, with no ring lines, numbers, white dot or aiming lines inside it. Ring lines outside the black area SHALL be an option. "Plain black disc" SHALL be the default style, because it makes detection more robust.

Priority: M (Must) · Milestone: M8 · Ref: 13 §9 · Origin: `oosst-spec/docs/03-scatt-feature-parity.md`

#### Scenario: Plain black disc is the default
- **WHEN** a client opens the target print tool for the first time
- **THEN** the style is "plain black disc"

#### Scenario: Nothing inside the black area
- **WHEN** the user exports 25 m Rapid Fire Pistol in the style "plain black disc"
- **THEN** the export has one filled black disc of 500 · k mm, and no white line, ring line or aiming line inside it

#### Scenario: Ring lines outside the black are an option
- **WHEN** the user exports 10 m Air Pistol in the style "plain black disc" with "ring lines outside the black" on
- **THEN** the export has the ring lines of rings 1 to 6 and no ring line inside the black disc
- **AND WHEN** the option is off
- **THEN** the export has only the black disc, the card outline, the centre marks, the rulers and the footer

#### Scenario: Full official target
- **WHEN** the user selects the style "full official target"
- **THEN** the export has every ring of the definition, with white ring lines inside the black area and the white parts of the definition, such as the 10-dot or the white aiming lines

#### Scenario: Scoring does not depend on the style
- **WHEN** the user practises on a target printed in either style
- **THEN** scores come from the target geometry in nominal mm, with the same values for both styles
