## MODIFIED Requirements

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
- **THEN** each sheet has a footer with the target name, the discipline, D, e, k, the printer correction, the date and the OOSST version

#### Scenario: Paper size and orientation
- **WHEN** the user selects A4, A3, Letter, or a custom size from 100 × 100 mm to 1000 × 1500 mm
- **THEN** each PDF page and the SVG have that size in mm, in the orientation that needs fewer sheets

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
