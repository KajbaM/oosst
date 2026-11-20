# Tools Specification

## Purpose

Tools that help the user set up reduced-distance practice: calculators for the print scale, the target size, the mounting height and the lens, and the target print tool.

## Requirements

### Requirement: FR-TOOL-003 Distance scaling calculator
The system SHALL have a Tools view with a reduced-distance calculator. For a discipline, a practice distance D (muzzle to target face) and an eye offset e (eye to muzzle, default 0.7 m), it SHALL show the print scale `k = (D + e) / (D_nom + e)`, the scaled card size, black diameter and 10-ring diameter, and the largest practice distance that fits one A4 sheet and one A3 sheet.

Priority: M (Must) · Milestone: M8 · Ref: 13 §9, 10 §7 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Tools tab for every role
- **WHEN** a client with the role `owner`, `coach` or `viewer` opens the app
- **THEN** the top bar shows the Tools tab after History, and the tab opens the tools

#### Scenario: Scale with the eye offset
- **WHEN** the user selects 10 m Air Pistol, a practice distance of 5.0 m and an eye offset of 0.7 m
- **THEN** the tool shows k = 0.5327, card 90.6 × 90.6 mm, black Ø 31.7 mm and 10-ring Ø 6.1 mm

#### Scenario: Zero eye offset gives the plain ratio
- **WHEN** the user sets the eye offset to 0 m with 10 m Air Pistol at 5.0 m
- **THEN** the tool shows k = 0.5000 and black Ø 29.8 mm

#### Scenario: Practice distance longer than the nominal distance
- **WHEN** the user enters a practice distance longer than the nominal distance of the discipline
- **THEN** the tool shows a validation message on the distance field and shows no result values

#### Scenario: Single-sheet fit
- **WHEN** the user selects 25 m Pistol
- **THEN** the tool shows the largest practice distance for which the scaled card, the rulers and the footer fit on one A4 sheet and on one A3 sheet, with the page layout of the target print tool

#### Scenario: Inputs are kept per client
- **WHEN** the user changes the discipline, the practice distance, the eye offset or the eye height and reloads the page
- **THEN** the tool shows the changed values from the client settings keys `tools.*`, and a second client keeps its own values

### Requirement: FR-TOOL-002 Target height calculator
The reduced-distance calculator SHALL show the mounting height of the scaled target centre, `h = h_eye + (H − h_eye) · k`, and the elevation angle of the line of sight, `atan((H − h_eye) / (D_nom + e))`. H is the official centre height of the discipline. h_eye is the eye height of the shooter in the shooting position. The line of sight then has the same elevation angle as on the real range.

Priority: M (Must) · Milestone: M8 · Ref: 10 §7 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Mounting height with the eye offset
- **WHEN** the user selects 10 m Air Pistol (H = 1.40 m), a practice distance of 5.0 m, an eye offset of 0.7 m and an eye height of 1.60 m
- **THEN** the tool shows a mounting height of 1.493 m and an elevation angle of −1.07°

#### Scenario: Target above the eye
- **WHEN** the user selects 50 m Rifle Prone (H = 0.75 m), a practice distance of 10.0 m, an eye offset of 0.7 m and an eye height of 0.30 m
- **THEN** the tool shows k = 0.2110, a mounting height of 0.395 m and an elevation angle of +0.51°

#### Scenario: Eye height out of range
- **WHEN** the user enters an eye height outside the range of `tools.eye_height_m`
- **THEN** the tool shows a validation message and shows no mounting height

### Requirement: FR-TOOL-004 Lens/FOV calculator
The system SHALL have a lens calculator. For a discipline, a practice distance, an eye offset, a pixel pitch and an image width, it SHALL calculate the focal length from a wanted black diameter in px, or the black diameter in px from a focal length. It SHALL show the scale in px per nominal mm and the horizontal field of view in nominal mm.

Priority: S (Should) · Milestone: M8 · Ref: 06 §3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Focal length from the black diameter
- **WHEN** the user selects 10 m Air Pistol at 5.0 m with an eye offset of 0.7 m, a pixel pitch of 3.0 µm, an image width of 640 px and a wanted black Ø of 100 px
- **THEN** the tool shows 1.68 px/mm, a focal length of 47.3 mm and a field of view of 381 nominal mm

#### Scenario: Black diameter from the focal length
- **WHEN** the user enters a focal length of 50 mm with the same discipline, distance, offset and camera values
- **THEN** the tool shows a black Ø of 105.7 px and 1.78 px/mm

#### Scenario: Black diameter outside the recommended range
- **WHEN** the calculated or wanted black Ø is less than 80 px or more than 200 px
- **THEN** the tool shows a warning with the recommended range 80–200 px and the acceptable range 60–250 px

#### Scenario: Camera values come from the equipment profile
- **WHEN** the equipment profile has `lens.pixel_pitch_mm`, `lens.focal_mm` or a camera width
- **THEN** the lens calculator starts with these values, and the user can change them in the tool without a change to the profile

#### Scenario: Link from the setup assistant
- **WHEN** the user selects the lens calculator link in the scale-lock step of the calibration wizard
- **THEN** the app opens the lens calculator in the Tools view
