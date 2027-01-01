# Tools Specification

## Purpose

Tools that help the user set up reduced-distance practice: calculators for the print scale, the target size, the mounting height and the lens, and the target print tool.

## Requirements

### Requirement: FR-TOOL-003 Distance scaling calculator
The system SHALL have a Tools view with a reduced-distance calculator. For a discipline, a practice distance D (muzzle to target face) and an eye offset e (eye to muzzle, default 0.7 m), it SHALL show the print scale `k = (D + e) / (D_nom + e)`, the scaled card size, black diameter and 10-ring diameter, and the largest practice distance that fits one A4 sheet and one A3 sheet.

Priority: M (Must) · Milestone: M8 · Ref: 13 §9, 10 §7 · Origin: `docs/archive/04-functional-requirements.md`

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

### Requirement: FR-TOOL-004 Lens/FOV calculator
The system SHALL have a lens calculator. For a discipline, a practice distance, an eye offset, a pixel pitch and an image width, it SHALL calculate the focal length from a wanted black diameter in px, or the black diameter in px from a focal length. It SHALL show the scale in px per nominal mm and the horizontal field of view in nominal mm.

Priority: S (Should) · Milestone: M8 · Ref: 06 §3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Focal length from the black diameter
- **WHEN** the user selects 10 m Air Pistol at 5.0 m with an eye offset of 0.7 m, a pixel pitch of 3.0 µm, an image width of 640 px and a wanted black Ø of 100 px
- **THEN** the tool shows 1.68 px/mm, a focal length of 47.3 mm and a field of view of 381 nominal mm

#### Scenario: Black diameter from the focal length
- **WHEN** the user enters a focal length of 50 mm with the same discipline, distance, offset and camera values
- **THEN** the tool shows a black Ø of 105.7 px and 1.78 px/mm

#### Scenario: Black diameter outside the recommended range
- **WHEN** the calculated or wanted black Ø is less than 80 px, or more than the image width
- **THEN** the tool shows a warning with the recommended minimum of 80 px and the acceptable minimum of 60 px; 339 px in an image 640 px wide gives no warning

#### Scenario: Camera values come from the equipment profile
- **WHEN** the equipment profile has `lens.pixel_pitch_mm`, `lens.focal_mm` or a mode of the selected camera
- **THEN** the lens calculator starts with these values, and the user can change them in the tool without a change to the profile

#### Scenario: Image size of the selected camera
- **WHEN** the profile has two cameras, and the mode of the selected camera is 1920 × 1200 px
- **THEN** the lens calculator starts with an image width of 1920 px and an image height of 1200 px

#### Scenario: Link from the setup assistant
- **WHEN** the user selects the lens calculator link in the scale-lock step of the calibration wizard
- **THEN** the app opens the lens calculator in the Tools view

#### Scenario: Lens of the equipment profile
- **WHEN** the user sets focal length 8 mm and pixel pitch 0.003 mm in "Lens of this profile" of Settings → Equipment profiles (`web/e2e/lensProfile.spec.ts`)
- **THEN** the current profile stores `lens.focal_mm` 8 and `lens.pixel_pitch_mm` 0.003, and the lens calculator starts with the focal length 8 mm and the pixel pitch 3 µm

### Requirement: FR-TOOL-001 Target print
The system SHALL have a target print tool. It SHALL draw the target of a discipline at the print scale k of the Reduced distance tool, or at a k that the user enters, on A4, A3, Letter or a custom paper size. Each export SHALL have a true 100 mm ruler, a 100 nominal-mm ruler, centre marks and a footer. The tool SHALL export PDF and SVG at true size.

Priority: M (Must) · Milestone: M8 · Ref: 13 §9, 06 §5.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Scale from the Reduced distance tool
- **WHEN** the user opens the target print tool with 10 m Air Pistol, a practice distance of 5.0 m and an eye offset of 0.7 m in the Reduced distance tool
- **THEN** the tool uses k = 0.5327, and the exported black disc has a diameter of 31.70 mm ± 0.01 mm in the PDF and the SVG

#### Scenario: Scale entered directly
- **WHEN** the user selects "enter k" and enters 0.25
- **THEN** the tool draws the target at k = 0.25, and the footer shows k = 0.2500 and no distance

#### Scenario: Rulers
- **WHEN** the user exports a PDF or an SVG at k = 0.5
- **THEN** the first sheet has a ruler of 100.0 mm marked "100 mm (true)" and a ruler of 50.0 mm marked "100 nominal mm", each with a tick at each 10 mm of its own scale

#### Scenario: Centre marks do not touch the black
- **WHEN** the tool draws the target in either style
- **THEN** the centre marks are short lines on the four card edges, on the horizontal and vertical axes through the centre, and no mark is inside the black area

#### Scenario: Footer
- **WHEN** the user exports a PDF or an SVG
- **THEN** each sheet has a footer with the target name, the discipline, D, e, k, the printer correction, the date and the OOSST version; on a small sheet, the footer has more lines and stays on the sheet

#### Scenario: Paper size and orientation
- **WHEN** the user selects A4, A3, Letter, or a custom size from 100 × 100 mm to 1000 × 1500 mm
- **THEN** each PDF page and the SVG have that size in mm, in the orientation that needs fewer sheets

#### Scenario: Narrow paper
- **WHEN** the paper is 100 × 150 mm, and the card needs one sheet in both orientations (`crates/oosst-core/src/geometry/reduced_tests.rs`)
- **THEN** the page is in landscape, because it then has room for the complete 100 mm ruler

#### Scenario: Tiling
- **WHEN** the scaled card does not fit the printable area of one sheet
- **THEN** the tool shows the sheet count before the export, and puts the card on the fewest sheets with an overlap of 10 mm, alignment marks in each overlap and the label "row r / column c" on each sheet

#### Scenario: Copies per sheet
- **WHEN** the user selects "fill the sheet" with 10 m Air Pistol at k = 0.3458 on A4
- **THEN** the sheet has 12 copies of the card in 3 columns and 4 rows, with cut lines between them

#### Scenario: Printer correction
- **WHEN** the user enters a measured true-ruler length of 99.2 mm
- **THEN** the next export draws all items at 100 / 99.2 of their size, the footer shows the correction +0.81 %, and the value stays in `tools.print.ruler_measured_mm`

#### Scenario: Printer correction out of range
- **WHEN** the user enters a measured length outside 90–110 mm
- **THEN** the tool shows a validation message and keeps the last valid correction

#### Scenario: Print warnings
- **WHEN** the target print tool is open
- **THEN** it shows a warning to print at 100 % ("Actual size", no "Fit to page"), and a warning to use carbon-based black such as laser toner for infrared cameras

#### Scenario: Thin ring lines stay visible
- **WHEN** a ring line width times k is less than 0.10 mm
- **THEN** the tool draws the line 0.10 mm wide, centred on the ring diameter

#### Scenario: Inputs are kept per client
- **WHEN** the user changes the style, the paper, the copies option or the printer correction and reloads the page
- **THEN** the tool shows the changed values from the client settings keys `tools.print.*`

#### Scenario: Date in the footer
- **WHEN** the user exports a target at 00:30 local time in a time zone east of UTC
- **THEN** the footer has the local date of that day

### Requirement: FR-TOOL-005 Latency test mode
The Tools view SHALL have a latency test for the glass-to-glass check of docs/19 §7: a dark disc that jumps between two positions every 500 ms, the steps of the phone-video measurement, and the latencies that the station (capture to sending, p95) and the browser (capture to arrival, p50/p95) measure.

Priority: S (Should) · Milestone: M9 · Ref: 19 §7 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user opens `#tools/latency` and clicks Start, then Stop (`web/e2e/latencyTool.spec.ts`)
- **THEN** the disc moves from left to right and back within 1.5 s each, the jump count stops when the test stops, and the station and browser latencies show in ms or as "--" before a measurement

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

#### Scenario: Group of another discipline
- **WHEN** the tool has the discipline 10 m Air Pistol, and the user takes the group of a 25 m Pistol session
- **THEN** the tool selects 25 m Pistol, and the clicks are for 25 m

#### Scenario: Negative group centre on a phone
- **WHEN** the user selects a field of the group centre on a phone (`web/e2e/tools.spec.ts`)
- **THEN** the field does not ask for the decimal keypad, because this keypad has no minus key on an iPhone
