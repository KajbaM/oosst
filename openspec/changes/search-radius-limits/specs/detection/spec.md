## ADDED Requirements

### Requirement: FR-DET-017 Radius limits of the user
With `d1.radius_limits` = `manual`, all searches SHALL accept only discs with a radius from `d1.r_min_pct` to `d1.r_max_pct`, also with a locked scale. With `auto` (default), a locked scale SHALL give the limits. A calibrated radius outside the manual limits SHALL not be used by the tracker, and the Detection page SHALL show a note. The user SHALL be able to enter the limits in px or in % of the image width.

Priority: M (Must) · Milestone: - · Ref: 08 §4.1

#### Scenario: Two dark discs
- **WHEN** a 1920×1080 frame has a disc of 60 px and a disc of 150 px with more contrast, and the manual limits are 2.6 % and 3.6 % of the image width (`crates/oosst-core/src/vision/search_tests.rs`)
- **THEN** the search finds the disc of 60 px and not the disc of 150 px

#### Scenario: Wrong calibration
- **WHEN** the calibrated radius is 85 px and the manual limits exclude it
- **THEN** the tracker uses no expected radius, its samples get `SCALE_UNLOCKED`, and the Detection page shows the calibrated radius and the limits in a note

#### Scenario: Input in px
- **WHEN** the user clicks "Use px" with a camera mode of 1920 px width and enters 60 (`web/src/frameWidth.test.tsx`)
- **THEN** the station gets 3.125 % of the image width

#### Scenario: Circles on the preview
- **WHEN** the mode is `manual` and the camera preview of the Detection page is on (`web/src/radiusLimits.test.tsx`)
- **THEN** the preview shows two circles with the minimum and the maximum radius
