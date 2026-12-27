# Tools: delta of robust-detection

## MODIFIED Requirements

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
