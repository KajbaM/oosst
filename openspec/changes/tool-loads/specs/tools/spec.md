## MODIFIED Requirements

### Requirement: FR-TOOL-002 Target height calculator
The reduced-distance calculator SHALL show the mounting height of the scaled target centre, `h = h_eye + (H − h_eye) · k`, and the elevation angle of the line of sight, `atan((H − h_eye) / (D_nom + e))`. H is the official centre height of the discipline. h_eye is the eye height of the shooter in the shooting position. The line of sight then has the same elevation angle as on the real range.

Priority: M (Must) · Milestone: M8 · Ref: 10 §7 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Mounting height with the eye offset
- **WHEN** the user selects 10 m Air Pistol (H = 1.40 m), a practice distance of 5.0 m, an eye offset of 0.7 m and an eye height of 1.60 m
- **THEN** the tool shows a mounting height of 1.493 m and an elevation angle of −1.07°

#### Scenario: Target above the eye
- **WHEN** the user selects 50 m Rifle Prone (H = 0.75 m), a practice distance of 10.0 m, an eye offset of 0.7 m and an eye height of 0.30 m
- **THEN** the tool shows k = 0.2110, a mounting height of 0.395 m and an elevation angle of +0.51°

#### Scenario: Eye height out of range
- **WHEN** the user enters an eye height outside the range of `tools.eye_height_m`
- **THEN** the tool shows a validation message and shows no mounting height

#### Scenario: Failed read of the disciplines
- **WHEN** the first read of the disciplines fails, and the next read works (`web/src/viewLoads.test.tsx`)
- **THEN** the Tools view shows the error, reads the disciplines again after 5 s, and shows no error after the good answer

#### Scenario: Equipment values after a typed value
- **WHEN** the user types an image width of 1000 px, and the equipment profile with 1920 × 1080 px arrives later (`web/src/viewLoads.test.tsx`)
- **THEN** the width stays 1000 px, and the height becomes 1080 px
