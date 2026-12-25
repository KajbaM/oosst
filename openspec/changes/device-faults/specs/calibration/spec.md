## MODIFIED Requirements

### Requirement: FR-CAL-004 Scale modes locked/auto/manual
The scale modes `locked` and `manual` SHALL use `s_locked`. The mode `auto` SHALL use the running estimate, or refuse a transform without one. The scale-lock step SHALL set s_locked = median(r) / R_ref (R_ref: half the black diameter) from the first window of ≥ 100 valid detections over ≥ 1 s, and SHALL report the radius spread. "Lock scale" SHALL refuse a disc below the tracking gate.

Priority: M (Must) · Milestone: M6 · Ref: 10 §4.2, §6.3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core builds the aim transform of a 640×480 frame (`crates/oosst-core/src/geometry/params.rs`)
- **THEN** `auto` without an estimate is refused with `InvalidScale`, `auto` with the estimate 1.5 px/mm uses 1.5 px/mm, and `locked` at 2.0 px/mm uses 2.0 px/mm and ignores the estimate 1.5 px/mm

#### Scenario: Scale lock collects enough samples
- **WHEN** the user runs the scale-lock step
- **THEN** the station collects at least 100 valid detections over at least 1 s and sets s_locked = median(r) / R_ref

#### Scenario: Unstable detection warning
- **WHEN** the IQR of r divided by the median is above 2 %
- **THEN** the report shows the spread and warns about unstable detection with advice on lighting or focus

#### Scenario: Window limits
- **WHEN** the step gets detections with r = 50 px at 500 fps, and then at 10 fps (`crates/oosst-core/src/wizard/tests.rs`)
- **THEN** at 500 fps the result comes with the 501st detection after 1 000 000 µs, at 10 fps it comes with the 100th detection, a detection without a radius is not valid, s_locked is 50 / 29.75 px/mm, and accept stores mode `locked` with `r_ref_mm` 29.75

#### Scenario: Spread limit
- **WHEN** the radii spread evenly by ±1.5 %, and then by ±3 %
- **THEN** the first spread is below 2 % and stable without a warning, the second spread is between 2 % and 4 % with a warning that contains "lighting" and "focus", and the warning does not block the result

#### Scenario: Station scale lock and radius gate
- **WHEN** the station runs the scale-lock step on a simulated camera at 2.0 px/mm and the user accepts (`crates/oosst-station/tests/calibration_wizard.rs`)
- **THEN** s_locked is 2.0 ± 0.02 px/mm with a measured IQR above 0, a `wizard` version stores mode `locked`, and the tracker radius gate becomes s_locked × 29.75 px

#### Scenario: Manual scale
- **WHEN** the core builds the aim transform with the mode `manual` and the entered scale 3.25 px/mm (`crates/oosst-core/src/geometry/params.rs`)
- **THEN** the transform uses 3.25 px/mm with and without the estimate 1.5 px/mm, and `manual` without an entered scale is refused with `InvalidScale`

#### Scenario: Saved camera that is not connected
- **WHEN** the saved camera has a scale lock for the target and is not connected (`web/e2e/calibrationProfiles.spec.ts`)
- **THEN** the Calibration page shows the stored scale in px/mm, and it shows no scale state when no camera is saved

#### Scenario: Lock scale without a certain disc
- **WHEN** "Lock scale" on the Camera page finds only a spot with the radius 5.89 px and the confidence 0.00, and `gate.min_confidence` is 0.5 (`crates/oosst-station/src/camera/platform.rs`)
- **THEN** the station refuses the lock with the confidence, the limit and the advice about the aim, the focus and the light, and the stored scale does not change

#### Scenario: Scale lock while the camera reads its modes
- **WHEN** the user locks the scale before the camera gives its modes (`web/src/lateAnswers.test.tsx`)
- **THEN** the page keeps the new scale after the modes arrive

#### Scenario: Target check with a slow camera
- **WHEN** automatic exposure lowers the camera to 5 fps, and the user finds the target or locks the scale 220 ms after the newest frame (`crates/oosst-station/src/camera/platform.rs`)
- **THEN** the station uses the newest frame, and it says "Camera processing is falling behind" only when this frame is older than 100 ms and older than two periods of the delivered rate, or older than 1 s
