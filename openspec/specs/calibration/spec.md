# Calibration Specification

## Purpose
The transform from a raw detection to the aim point, and the calibration of orientation, scale, roll, A/V offset and zero, with calibration profiles and versions. Narrative and formulas: `docs/design/10-coordinates-and-calibration.md`.

## Requirements

### Requirement: FR-CAL-001 One detection-to-aim-point transform in the core
The core SHALL map each raw detection (u, v) to the aim point with one transform: the orientation, the optional lens correction, a_cam = ((u0 − u)/s, (v − v0)/s), the roll correction R(−φ) and then the zero Z. The station SHALL use this core transform for every aim sample and shot. The inverse transform SHALL give back the raw pixel.

Priority: M (Must) · Milestone: M1 · Ref: 10 §4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core transforms raw points of a 640×480 frame at s = 2 px/mm with the default settings (`crates/oosst-core/src/geometry/mod.rs`)
- **THEN** +10 px in u gives (−5, 0) mm, +10 px in v gives (0, +5) mm, roll 10° turns (10, 0) mm to (9.848, −1.736) mm within 0.0005 mm, and the zero (0.5, −0.25) mm added to (1, 1) mm gives (1.5, 0.75) mm

#### Scenario: Station uses the complete transform
- **WHEN** the simulator places the target +10 px in u with s = 2 px/mm, mirror_h true, roll 0 and zero 0
- **THEN** the station aim point is (+5.0, 0.0) mm (AT-CAL-02)

#### Scenario: Roll is applied
- **WHEN** the calibration has roll 10 degrees and a_cam is (10, 0) mm
- **THEN** the station aim point is (9.848, -1.736) mm within 0.001 mm (AT-CAL-04)

#### Scenario: Station scales the camera offset (AT-CAL-01, AT-CAL-03)
- **WHEN** the camera path gets a target +10 px in u, and then +10 px in v, with a locked scale of 2 px/mm (`crates/oosst-station/src/ws_calibration_tests.rs`)
- **THEN** every aim sample is (−5, 0) mm, and then (0, +5) mm, within 0.000001 mm

#### Scenario: Inverse transform and calibrated centre
- **WHEN** the zero is (2, 0) mm on a 640×480 frame at 2 px/mm, and a lens correction with k1 −0.05 and focal 600 px is added
- **THEN** the raw pixel of the aim point (0, 0) is (323.5, 239.5), the lens round trip of (30, −20) mm is within 0.000001 mm, and a non-finite aim point is refused

### Requirement: FR-CAL-002 Orientation settings, and a wizard that auto-detects sign errors
The orientation SHALL be `rotate` (0, 90, 180 or 270 degrees clockwise), `mirror_h` and `mirror_v`, applied to the raw pixels before the scale. Other rotations SHALL be refused. The orientation step of the wizard SHALL measure a move right and a move up, and SHALL propose the orientation that gives +x for right and +y for up.

Priority: M (Must) · Milestone: M6 · Ref: 10 §3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core orients the raw point (100, 50) of a 640×480 frame (`crates/oosst-core/src/geometry/mod.rs`, T6 to T8)
- **THEN** rotate 90 gives (429, 100) in a 480×640 frame, rotate 180 gives (539, 429) in a 640×480 frame, rotate 270 gives (50, 539) in a 480×640 frame, and rotate 45 is refused with `InvalidOrientation`

#### Scenario: Wizard detects a mirrored axis
- **WHEN** the simulated camera is mirrored horizontally and the user moves the muzzle to the right
- **THEN** the wizard detects that the aim point moves in -x and proposes mirror_h

#### Scenario: Wizard detects a rotation
- **WHEN** the simulated camera is rotated 90 degrees and the user moves the muzzle right, then up
- **THEN** the wizard proposes rotate 90 and the next check passes with +x then +y

#### Scenario: A lift and a hold are not a move
- **WHEN** a simulated shooter lifts the gun and holds it for 15 s with a hold of σ = 4 mm, with 2 and 7.2 px/mm in a 1920×1080 image (`crates/oosst-core/src/wizard/tests.rs`)
- **THEN** the orientation step finds no move; when the shooter also moves the muzzle right and up, by 60 mm and by 35 mm on the target, the step finds +x and +y

#### Scenario: Station stores the orientation from now
- **WHEN** the station runs the orientation step on a mirrored simulated camera and the user accepts (`crates/oosst-station/tests/calibration_wizard.rs`)
- **THEN** the proposal is the scenario orientation with `up_ok` true and `right_ok` false, a version with reason `wizard` becomes current, and its version event has a time above 0

#### Scenario: Manual orientation change
- **WHEN** a client sends `PATCH /api/v1/calibration-profiles/current` with rotate 90 and roll 5° at 1 px/mm (`crates/oosst-station/src/ws_calibration_tests.rs`)
- **THEN** a `manual` version is stored, +10 px in u gives (10·sin 5°, 10·cos 5°) mm, rotate 45 or roll 45.5 is refused with 400, and a running session refuses the change with 409

#### Scenario: Preview follows the orientation
- **WHEN** the preview of a 640×480 frame has rotate 90 and roll 5° (`web/src/previewOrientation.test.ts`)
- **THEN** the CSS transform is `rotate(95deg) scale(0.75, 0.75)`, and mirror_h with rotate 180 gives `rotate(180deg) scale(-1, 1)`

#### Scenario: Field without its stored value
- **WHEN** Settings → Calibration opens, and the stored orientation (rotate 180, mirror_h) did not arrive yet (`web/src/viewLoads.test.tsx`)
- **THEN** the orientation and roll fields take no input, and they show rotate 180 and take input after the answer

#### Scenario: Roll while the station stores a rotation
- **WHEN** the user selects rotate 180 in Settings → Calibration and types the roll 1.5° before the answer of the station (`web/src/zeroFields.test.tsx`)
- **THEN** the roll field keeps 1.5 after the answer, and the station gets the roll 1.5° with rotate 180 when the field loses the focus

### Requirement: FR-CAL-003 Image-quality assistant
The station SHALL measure the tracked circle: the 10–90 % edge width (target < 4 % of the radius, at least 2 px), the contrast (median background − median black) / 255 (target > 0.35) and the blur at 50 mm/s for the exposure (target ≤ 0.1 mm). The wizard SHALL show these checks and the frame rate, with advice. The wizard and the camera preview SHALL show a focus bar with the best value.

Priority: S (Should) · Milestone: M6 · Ref: 10 §6.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core measures synthetic frames with a Gaussian edge blur σ of 0, 0.5, 0.7, 1.0 and 1.5 px (`crates/oosst-core/src/vision/quality.rs`)
- **THEN** each edge width is within 0.15 px of √((2.563 σ)² + 1.28²), paper 200 and black 25 give a contrast of 175 / 255 ± 0.02, and an exposure of 1500 µs gives a blur of 0.075 mm (pass) and 4000 µs gives 0.2 mm (fail)

#### Scenario: Station measurement
- **WHEN** a simulated camera session runs with an optical blur σ of 1.0 px and of 0.3 px (`crates/oosst-station/tests/image_quality.rs`)
- **THEN** the camera performance reports an edge width of 2.3 px to 3.4 px with `sharp` false and a contrast of 0.6 to 0.75, and with 0.3 px an edge width below 2 px with `sharp` true

#### Scenario: Wizard step
- **WHEN** the chained wizard reaches the image-quality step with the simulated camera (`web/e2e/wizard.spec.ts`)
- **THEN** the step lists the sharpness, contrast, motion blur and frame rate checks, and Accept passes the step without a parameter change (`crates/oosst-core/src/wizard/tests.rs`)

#### Scenario: Unknown exposure time
- **WHEN** the camera does not report its exposure time, as the simulated camera (`web/e2e/wizard.spec.ts`)
- **THEN** the motion blur check of the wizard shows "No value" and not "Fail", and the advice says that the camera does not report its exposure time

#### Scenario: Focus value far out of focus
- **WHEN** the core measures synthetic frames with a blur σ from 12 px to 0.3 px (`crates/oosst-core/src/vision/quality.rs`), and the simulated camera has a blur σ of 5 px with `gate.spike_filter` off (`crates/oosst-station/tests/image_quality.rs`)
- **THEN** each edge width is within 20 % of √((2.563 σ)² + 1.28²), the focus value rises with each step to the focus, and the camera reports a focus value of 7 % to 14 %

#### Scenario: Focus bar of the camera preview
- **WHEN** the user starts the preview in the Camera group with a sharp simulated camera, and the simulated shooter then lowers the pistol (`web/e2e/cameraPreview.spec.ts`)
- **THEN** the bar shows 64 % or more with "The image is sharp.", then the text says that the station does not find the black disc, and the best value stays until "Reset best"

#### Scenario: New start of the camera
- **WHEN** the capture of the camera ends and starts again, for example after "Stop preview" or a mode change (`crates/oosst-station/tests/image_quality.rs`, `web/src/FocusMeter.test.tsx`)
- **THEN** the performance answer of the ended capture has no image quality, and the bar starts without a best value; a failed read keeps the best value

#### Scenario: Ring lines of the target
- **WHEN** the core measures the black of the air rifle and the air pistol target with all its ring lines, with a radius of 30, 60 and 120 px and a blur σ from 9 px to 0.3 px (`crates/oosst-core/src/vision/quality.rs`)
- **THEN** the focus value rises with each step to the focus, and it is within 20 % of the value without ring lines

#### Scenario: Sharpness and resolution
- **WHEN** the core measures synthetic frames of a disc with a radius of 50, 100 and 170 px, with an edge blur σ of 1.2 % and of 2.5 % of the radius (`crates/oosst-core/src/vision/quality.rs`)
- **THEN** each frame with 1.2 % is sharp, and no frame with 2.5 % is sharp

### Requirement: FR-CAL-004 Scale modes locked/auto/manual
The scale modes `locked` and `manual` SHALL use `s_locked`, for its image size only. `auto` SHALL use the last scale lock of the camera, or refuse the transform. The lock step SHALL set s_locked = median(r) / R_ref (the black radius) from ≥ 100 valid detections over ≥ 1 s, report the spread, and repeat until it is ≤ 2 %. "Lock scale" SHALL refuse a disc below the gate.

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

#### Scenario: A gun that comes up during the measurement
- **WHEN** the radius changes during the first window, so that its spread is above 2 %, and the user then holds still (`crates/oosst-core/src/wizard/scale.rs`)
- **THEN** a later window with a smaller spread replaces the result without an action of the user, the warning goes away, and a stable result does not change after that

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
- **WHEN** "Lock scale" on the Camera page finds only a spot with the radius 5.89 px and the confidence 0.00, and `gate.min_confidence` is 0.5 (`crates/oosst-station/src/camera/platform/tests.rs`)
- **THEN** the station refuses the lock with the confidence, the limit and the advice about the aim, the focus and the light, and the stored scale does not change

#### Scenario: Scale lock while the camera reads its modes
- **WHEN** the user locks the scale before the camera gives its modes (`web/src/lateAnswers.test.tsx`)
- **THEN** the page keeps the new scale after the modes arrive

#### Scenario: Target check with a slow camera
- **WHEN** automatic exposure lowers the camera to 5 fps, and the user finds the target or locks the scale 220 ms after the newest frame (`crates/oosst-station/src/camera/platform/tests.rs`)
- **THEN** the station uses the newest frame, and it says "Camera processing is falling behind" only when this frame is older than 100 ms and older than two periods of the delivered rate, or older than 1 s

#### Scenario: Another image size
- **WHEN** the scale was locked at 96×96 px and the camera gives frames of 64×48 px (`crates/oosst-station/src/ws_calibration_tests.rs`)
- **THEN** the frames have no aim point, the station has no scale for the target, it refuses a new camera session, and the wizard measures the scale again

#### Scenario: Two equipment profiles with different image sizes
- **WHEN** profile A has a scale of 640×480 px and profile B has a scale of 1280×720 px of the same camera and target, and the user selects A again (`crates/oosst-station/src/camera/aim.rs`)
- **THEN** the station uses the scale of A with 640×480 px, and the aim continues without a new scale lock

#### Scenario: Lock scale keeps the zero
- **WHEN** the target has the zero (3.2, −1.0) mm and the user presses "Lock scale"
- **THEN** the answer and the fields show the zero (3.2, −1.0) mm

### Requirement: FR-CAL-005 Roll wizard (PCA of a horizontal sweep, vertical verification)
The roll step SHALL set φ = atan2(e_y, e_x) of the major eigenvector of the a_cam samples of a horizontal sweep, folded into (−45°, 45°]. It SHALL then check that the principal axis of a vertical sweep after the roll correction is within 90° ± 5°, and SHALL refuse accept when the check fails.

Priority: S (Should) · Milestone: M6 · Ref: 10 §6.4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core gets sweeps of 200 points (`crates/oosst-core/src/geometry/mod.rs`)
- **THEN** a sweep at 7° gives 7° ± 0.5°, a vertical sweep at 97° passes and at 110° fails, a sweep at −170° folds to 10° ± 0.5°, and 5 equal points give `NoPrincipalAxis`

#### Scenario: Roll from a horizontal sweep
- **WHEN** the simulator sweeps horizontally at 7 degrees roll for 3 to 5 s
- **THEN** the wizard sets roll to 7 degrees within 0.5 degrees (AT-CAL-08)

#### Scenario: Vertical verification
- **WHEN** the vertical sweep principal axis is outside 90 plus or minus 5 degrees
- **THEN** the wizard rejects the result and asks the user to repeat
- **AND** a later correct vertical sweep replaces the rejected one without a retry

#### Scenario: Station roll step
- **WHEN** the station runs the roll step on the simulated 7° sweeps and the user accepts (`crates/oosst-station/tests/calibration_wizard.rs`)
- **THEN** the roll is 7° ± 0.5°, `vertical_ok` is true with the axis within 90° ± 5°, and a `wizard` version stores that roll

#### Scenario: Gun in a free hand
- **WHEN** the two sweeps have the sway of a free hand, which moves the target centre by more than 4.5 px in each 0.5 s (`crates/oosst-core/src/wizard/tests.rs`)
- **THEN** the step gives a roll within 3° of the camera roll and accepts the vertical sweep
- **AND** a hold with this sway, or one move of the gun without a return, gives no roll

### Requirement: FR-CAL-006 A/V tap-test wizard (median/MAD, acceptance criteria)
The video onset of a tap SHALL be the start of the first motion, 50 ms before to 200 ms after the sound, that is faster than the still aim by max(6σ, 0.3 px per frame). A sound without an onset, or with lost frames at the shake, SHALL NOT be a tap. The step SHALL store av_offset_us = median(t_video − t_audio), report the MAD, and accept only N ≥ 5 and MAD ≤ 3 ms.

Priority: M (Must) · Milestone: M6 · Ref: 09 §6.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core gets the deltas 11.2, 12.0, 12.4, 11.8, 12.1 and 30.0 ms (`crates/oosst-core/src/geometry/mod.rs`, C3)
- **THEN** `av_offset_us` is 12 050, the MAD is 300 µs and the result is accepted, 4 deltas are not accepted, and the deltas 0, 0, 5, 10 and 10 ms are not accepted

#### Scenario: Tap test accepts a consistent offset
- **WHEN** the simulator generates 6 taps with a 12 ms video delay and 1 ms jitter
- **THEN** the wizard measures the video onset per tap, stores av_offset_us within 1 ms of 12 ms and reports the MAD

#### Scenario: Tap test rejects inconsistent taps
- **WHEN** fewer than 5 taps are found or the MAD is above 3 ms
- **THEN** the wizard does not store the offset and asks the user to repeat

#### Scenario: Video onset between frames
- **WHEN** frames at 100 fps show a still aim, and a shake at 0.1 px/ms starts at 1.195 s (`crates/oosst-core/src/wizard/tests_tap.rs`)
- **THEN** the video onset is 1.195 s ± 1 µs, with a noise of 0.05 px it is 1.195 s ± 0.1 ms, also when the sound comes 30 ms after the shake, and there is no onset without a shake, without a still aim, and for a slow move at 0.025 px/ms

#### Scenario: Taps are 1 s apart
- **WHEN** a second sound comes 300 ms after a tap
- **THEN** the step does not count it as a tap

#### Scenario: Station takes sounds as taps
- **WHEN** a sound arrives while the tap-test step runs in a camera session (`crates/oosst-station/src/session_actor/tests_storage.rs`)
- **THEN** the session actor gives the sound to the step as a tap, not as a shot candidate

#### Scenario: The frame rate gives no systematic error
- **WHEN** the simulator gives taps with a 12 ms video delay at 60, 100, 125 and 250 fps, at 40 phases between the taps and the frames (`crates/oosst-core/src/wizard/tests_tap.rs`)
- **THEN** the mean offset at each frame rate is 12.0 ± 1 ms

#### Scenario: Lost frames at the shake
- **WHEN** two or more frames are missing at the threshold crossing, or in the 200 ms after the sound of a still aim, at 100 fps
- **THEN** the sound has no onset, with the problem `frames_lost`, and one missing frame still gives an onset

#### Scenario: Other sounds between the taps
- **WHEN** a sound comes from before the first detection of the step, a neighbour shoots 0.4 s before each of 6 taps, or 16 sounds without a shake come before the 6 taps
- **THEN** the step finds the 6 taps, it ignores and counts the early sound, and the list keeps the last 10 sounds without a shake with the problem `no_shake`

#### Scenario: AT-SHOT-06 offset of 8 taps
- **WHEN** the simulator gives 8 taps at 250 fps with a 12.0 ms video delay and up to 1 ms jitter, at 4 phases between the taps and the frames
- **THEN** `av_offset_us` is 12.0 ± 0.5 ms and the result is accepted

#### Scenario: The aim of the shooter sways
- **WHEN** the aim sways with an SD of 2 mm, and 100 taps with a shake of 3 mm come at 60, 100 and 250 fps, with an offset of −20 ms and of +12 ms
- **THEN** the step finds 95 or more of the 100 shakes, the median error is 1 ms or less (2.5 ms at 60 fps), and without a tap it finds a shake in 5 or fewer of 100 cases

#### Scenario: Gap before the found motion
- **WHEN** a shake starts at 1.195 s, the frames from 1.200 s to 1.270 s are lost, and the way back after the gap is faster than the limit
- **THEN** the sound has no onset, with the problem `frames_lost`

#### Scenario: Two frames with a short interval
- **WHEN** a frame comes 1 ms after the frame before it, at 100 fps, and the detection noise is 0.05 px
- **THEN** the step finds no shake

### Requirement: FR-CAL-018 Zero proposal after a quick zero
When a calibration phase without the wizard ends with at least 3 calibration shots, the station SHALL propose the zero change that moves their mean point of impact to the centre. The Live view SHALL show the place of the group and the choices to move or to keep the zero. The zero SHALL change only when the user selects it. The next shot, a zero change or the end of the session SHALL end the proposal.

Priority: S (Should) · Milestone: - · Ref: 10 §6.6, 12 §5 · Origin: 12 §5, 2027-01-01

#### Scenario: Quick zero with a group beside the centre
- **WHEN** a "Quick zero" session has 5 calibration shots at x = 3 mm (`crates/oosst-station/src/session_actor/tests_zero.rs`, `web/src/ZeroProposalCard.test.tsx`)
- **THEN** the Live view shows "3.0 mm right", "Move the zero" changes the zero by (−3, 0) mm from now on, and the proposal ends

#### Scenario: The user keeps the zero
- **WHEN** the user clicks "Keep the zero", or fires the first shot of the training
- **THEN** the card closes, and the zero does not change

#### Scenario: No proposal
- **WHEN** the phase has only 2 shots, or the session used the calibration wizard
- **THEN** the station makes no proposal, because the group is too small or the wizard has its own zeroing step

#### Scenario: Large change
- **WHEN** the group is 30 mm from the centre of the 10 m air pistol target
- **THEN** the card also shows the warning that the camera mount may have moved

### Requirement: FR-CAL-007 A calibration wizard chaining all steps, each also runnable individually
The core wizard SHALL run device check, orientation, image quality, scale lock, roll, A/V tap test, MPI zero and teach shots in that order, with accept, retry and skip. Each step SHALL also run alone. The station SHALL run the wizard in a calibration phase of a camera session, and SHALL create a `quick_zero_then_free` session when no session runs.

Priority: M (Must) · Milestone: M6 · Ref: 13 §7.5 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core wizard chains the steps, the device check, the orientation and the image quality pass, and the user skips the other steps (`crates/oosst-core/src/wizard/tests.rs`)
- **THEN** accept without a result is refused with `NoResult`, the steps come in the order above, the first three statuses are passed and the others are skipped, an upright camera changes nothing, a skip after the end is refused with `Finished`, and each step alone has one step

#### Scenario: Wizard chains the steps
- **WHEN** the user starts the calibration wizard
- **THEN** the wizard runs device check, orientation, image quality, scale lock, roll, tap test, zeroing and teach shots in that order, and each step can also run alone

#### Scenario: Random camera mounts each night
- **WHEN** the Nightly calibrates new stations with the complete wizard, each with a random rotation, mirror, roll up to 12°, scale and video delay, and the simulated gun does each step and then fires 5 control shots (`tools/random/kinds/calibration.mjs`, `docs/design/19-testing-and-quality.md` §2.9)
- **THEN** each step has a result, the measured video delay is within one frame period, and each control shot is within 1 % of the radius of the black plus 0.3 px of its true position

#### Scenario: Start without a session
- **WHEN** a client starts the wizard and no session runs (`crates/oosst-station/tests/calibration_wizard.rs`)
- **THEN** a running camera session with preset `quick_zero_then_free` starts in a calibration phase with 8 steps, a second start gets 409, and stop returns the session to the free phase

#### Scenario: Start during a session
- **WHEN** a client starts the orientation step during a free-training camera session
- **THEN** the same session enters a calibration phase with shot kind `calibration`, stop returns it to the free phase, and a match preset refuses the phase with `CalibrationNotAllowed` (`crates/oosst-core/src/session/tests_engine.rs`)

#### Scenario: Wizard of another device
- **WHEN** the Calibration page is open, another device starts the wizard, and the user presses "Start wizard" (`web/src/viewLoads.test.tsx`)
- **THEN** the page shows the reason of the refusal and the wizard that runs, with its Stop button

#### Scenario: Simulator mode with the default library
- **WHEN** the wizard runs in simulator mode with the default library (`crates/oosst-station/tests/calibration_wizard.rs`, `web/e2e/wizard.spec.ts`)
- **THEN** the wizard shows the result, stores no version, and states that the result is not stored

#### Scenario: Device and mode check
- **WHEN** the camera delivers 95 % or more of the requested rate, and the brightness change of the light is below `ui.footer.flicker_warn_pct` (`crates/oosst-core/src/wizard/tests.rs`)
- **THEN** accept passes the step; a lower rate or flickering light refuses accept, a missing measurement gives `NoResult`, and automatic exposure gives only advice

#### Scenario: Teach step
- **WHEN** the step `teach_shots` is active and the equipment profile has no taught shot
- **THEN** accept is refused with `NoResult`, and one taught fire kind (live or dry) passes the step without a parameter change

#### Scenario: Summary at the end
- **WHEN** the user accepts a mirrored orientation and the wizard ends (`web/e2e/wizard.spec.ts`)
- **THEN** the summary shows `orientation.mirror_h` with the value before and after, and a wizard without a change shows "No change"

#### Scenario: Another change while the wizard runs
- **WHEN** a client nudges the zero up by 0.5 mm while the orientation step runs alone, and the user then accepts the step (`crates/oosst-station/tests/calibration_wizard.rs`)
- **THEN** the new version has the accepted orientation and the nudged zero

#### Scenario: Zero change before the zeroing step ends
- **WHEN** a client changes the zero while the zeroing step is active or comes later in the wizard
- **THEN** the station refuses the change with 409, and the message tells the user to finish or stop the wizard

#### Scenario: Accept button of a refused result
- **WHEN** the orientation step has a result without a proposal, the vertical check of the roll failed, or the tap test is above the MAD limit (`web/src/wizardAccept.test.ts`)
- **THEN** "Accept" is not active; it is active for a proposal, a correct vertical check and an accepted tap test

#### Scenario: New station
- **WHEN** the camera has no scale for the target, and the user starts the wizard with all steps (`crates/oosst-station/tests/calibration_wizard.rs`, `web/e2e/wizard.spec.ts`)
- **THEN** the wizard starts a camera session, the steps up to the scale lock measure from the raw pixels, "Skip step" is not active at the scale lock, and after its accept the camera has a calibration and the session has aim points

#### Scenario: Tracker scale after the first scale lock
- **WHEN** a camera frame comes between the new calibration version and the new calibration of the camera (`crates/oosst-station/src/camera/aim.rs`)
- **THEN** the tracker reads the calibration again at a later frame, and it uses the scale and the expected radius

#### Scenario: Ready after the scale lock
- **WHEN** the user of a new station accepts the scale lock in the wizard with all steps (`web/e2e/wizard.spec.ts`, `web/src/wizardAccept.test.ts`)
- **THEN** the wizard says that the station is ready to measure shots and that the next steps are optional, "Stop wizard" becomes "Close wizard", and "Open the Live view" closes the wizard and shows the Live view

#### Scenario: New station and one step alone
- **WHEN** the camera has no scale for the target, and a client starts one of the steps roll, tap test, zeroing or teach shots alone (`crates/oosst-station/tests/calibration_wizard.rs`)
- **THEN** the station answers 409 with the text "The camera has no scale for this target. Run the step Scale lock first.", and it creates no session

#### Scenario: Stop before the first scale lock
- **WHEN** the user stops the wizard and the camera still has no scale for the target (`crates/oosst-station/tests/calibration_wizard.rs`)
- **THEN** the station ends and discards the session of the wizard, because it would have no aim points

#### Scenario: The wizard comes first on the page
- **WHEN** the owner opens Settings → Calibration on a station without a scale and starts the wizard (`web/e2e/wizard.spec.ts`)
- **THEN** the wizard is above the manual values with the target that it calibrates, the running wizard shows the only camera preview of the page, and the manual scale lock is hidden until the wizard ends

#### Scenario: From the wizard to the Live view
- **WHEN** the wizard ends and the user selects "Open the Live view" (`web/e2e/wizard.spec.ts`)
- **THEN** the wizard closes and the Live view shows

#### Scenario: Preview next to the steps
- **WHEN** the wizard ends or the user goes to another page (`web/src/WizardPreview.test.tsx`)
- **THEN** the page closes the preview stream, and the next requests of the page do not wait for it

#### Scenario: Preview without a picture
- **WHEN** the station refuses the preview while the wizard runs (`web/src/WizardPreview.test.tsx`)
- **THEN** the wizard shows the reason of the station and "Try again", which opens the preview again

#### Scenario: Next phase during the wizard
- **WHEN** a client sends `session.phase.next` while the wizard runs (`crates/oosst-station/tests/calibration_wizard.rs`)
- **THEN** the session continues in the free phase and the wizard ends

### Requirement: FR-CAL-010 MPI zeroing with N calibration shots (excluded from results)
The MPI zero step SHALL collect `calibration.mpi_shots` calibration shots (default 5, 3 to 20) and SHALL set Z_new = Z_old + (P_aim − MPI), with Z_old = the zero of the shots. Accept SHALL store a version with reason `mpi`. A zero change above the ring-8 radius SHALL give a warning. Calibration shots SHALL have kind `calibration` and SHALL not count in totals, series, statistics or metrics.

Priority: M (Must) · Milestone: M6 · Ref: 10 §6.6 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core step with 3 shots and the zero (0.5, −0.5) mm gets shots at (1, 1), (3, 1) and (2, 4) mm (`crates/oosst-core/src/wizard/tests_tap.rs`)
- **THEN** the MPI is (2, 2) mm, the change is (−2, −2) mm, the new zero is (−1.5, −2.5) mm, and a fourth shot is not taken

#### Scenario: MPI zero from calibration shots
- **WHEN** the user fires 3 calibration shots at (1,1), (3,1) and (2,4) mm while aiming at the centre
- **THEN** the zero changes by (-2, -2) mm (AT-CAL-06), a calibration version with reason mpi is stored and the shots have kind calibration

#### Scenario: Calibration shots are excluded
- **WHEN** a session contains calibration shots
- **THEN** the shots do not count in totals, series, statistics or metrics

#### Scenario: Session bar after the zeroing
- **WHEN** a "Quick zero" session has 5 calibration shots and the training phase starts (`web/src/SessionRuntime.test.ts`)
- **THEN** the session bar shows 0 shots and the total 0.0

#### Scenario: Large zero change
- **WHEN** the step asks for 1 shot and gets 3 shots at (30, 0) mm on the 10 m air pistol target
- **THEN** the step uses at least 3 shots, and the result is `large` with a warning, because the change is above the ring-8 radius of 24.0 mm

#### Scenario: Station MPI zero
- **WHEN** the station runs the zeroing step on the simulated shots of `cal_shots.json` (`crates/oosst-station/tests/calibration_wizard.rs`)
- **THEN** the shot positions and the change (−2, −2) mm are within 0.1 mm, the `mpi` version zero is the old zero plus the change, the session summary has no series, and the History analysis has 0 shots

#### Scenario: Second MPI zero of the same shots
- **WHEN** 3 shots are at x = 3 mm, and the user runs the MPI zero of the last 3 shots two times with the scope "from now" (`crates/oosst-station/src/session_actor/tests_zero.rs`)
- **THEN** the first one changes the zero by −3 mm, the second one by 0 mm, and the shots keep their places
- **AND WHEN** the user then runs it with the scope "whole session"
- **THEN** the shots move to 0 mm, and the zero stays −3 mm

#### Scenario: MPI zero with shots from before a zero change
- **WHEN** 2 shots at 3 mm come before a zero change of −2 mm "from now", and a shot with the same aim comes after it at 1 mm (`crates/oosst-station/src/session_actor/tests_zero.rs`)
- **THEN** the MPI zero of the 3 shots changes the zero by −1 mm

#### Scenario: Zero entry during the wizard
- **WHEN** the zeroing step of the wizard is active or comes later, and a client enters a zero in Settings (`crates/oosst-station/tests/calibration_wizard.rs`)
- **THEN** the station refuses the entry with 409, because the result of the step would replace it

### Requirement: FR-CAL-011 Last-shot correction by clicking the true or desired position
A last-shot correction SHALL set Z_new = Z_old + (p_click − p_last), with Z_old = the zero of the last shot, move the shots in its scope (`from_shot` default, `series`, `session`) by Δ and rescore them. In History, the correction of an ended session SHALL store a `last_shot` version for each version in scope, recompute the scores, write an audit entry and keep the live calibration.

Priority: M (Must) · Milestone: M5 · Ref: 10 §6.6 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the last shot is at (3, −1) mm, the click is at (0, 0) mm and Z_old is (0.5, 0.5) mm (AT-CAL-05, `crates/oosst-core/src/correction.rs`)
- **THEN** Z_new is (−2.5, 1.5) mm, Δ is (−3, +1) mm, and the moved shot at (0, 0) mm scores 109 tenths

#### Scenario: Correct an ended session from History
- **WHEN** the user corrects a shot of an ended session in History with scope whole session
- **THEN** a new calibration version is stored, every shot of the session moves by the same delta, scores are recomputed and an audit entry is written

#### Scenario: Live correction scopes
- **WHEN** a live session has 3 shots at (3, −1) mm and the user moves the last shot to (0, 0) mm with scope `from_shot` (`crates/oosst-station/src/session_actor/tests.rs`)
- **THEN** only shot 3 and its samples move and score 109 tenths, shot 2 keeps 105 tenths, later aims move by (−3, +1) mm, scope `session` moves every shot, and a non-finite click is refused

#### Scenario: Ended session numbers
- **WHEN** a click moves shot 12 of an ended session of 12 shots by −1 mm in x with scope `session` (`crates/oosst-station/src/history/correction.rs`)
- **THEN** one `last_shot` version with the old version as parent and zero (−0.5, 0) mm is stored, every shot is at x 0 with 109 tenths, the total is 12 × 109 tenths, and the current version of the profile does not change

#### Scenario: Running session is corrected only in Live
- **WHEN** a client sends `POST /api/v1/sessions/{id}/correct-shot` for a running session (`web/e2e/live.spec.ts`)
- **THEN** the station refuses the request with 409

#### Scenario: Deleted and excluded shots and rejected sounds
- **WHEN** a session has a counted, an excluded and a deleted shot and a rejected sound at 12 mm, and the user corrects the last counted shot to 2 mm for the complete session (`crates/oosst-station/src/session_actor/tests_runtime.rs`)
- **THEN** each shot moves to 2 mm and keeps its status, and after include, restore and promote the four shots are at 2 mm with the score 10

#### Scenario: Uncounted shots of a stored session
- **WHEN** the user corrects shot 4 of an ended session, and shot 5 is excluded and shot 6 is deleted (`crates/oosst-station/src/history/correction.rs`)
- **THEN** the shots 5 and 6 move by the same distance and keep their status

#### Scenario: Correction after a zero change from now on
- **WHEN** the last shot is at 3 mm, the user moves the zero by −2 mm "from now", and then moves the last shot to 0 mm (`crates/oosst-station/src/session_actor/tests_zero.rs`)
- **THEN** the last shot moves by −3 mm and the new zero is −3 mm, not −5 mm

#### Scenario: Last shot on the former target
- **WHEN** a client corrects the last shot after a target swap and before the first shot on the new target (`crates/oosst-station/src/session_actor/tests_runtime.rs`)
- **THEN** the station refuses the correction, because each target has its own zero

#### Scenario: The correction is for the shot that the user sees
- **WHEN** the last shot is excluded and the user selects "Adjust last shot" (`web/e2e/calibrationPanel.spec.ts`)
- **THEN** the correction is for the last shot that counts
- **AND WHEN** another shot is the last one when the station gets the request
- **THEN** the station refuses the request, and no shot and no zero changes

#### Scenario: Zero outside the range of the settings
- **WHEN** a last-shot correction or a manual change gives a zero outside the range of `calibration.zero_mm` (±500 mm)
- **THEN** the station refuses the correction, and no shot and no zero changes

#### Scenario: Many corrections of one session
- **WHEN** the user corrects a stored session eight times with the scope `session`, or a running session gets eight retroactive corrections (`crates/oosst-station/src/history/tests_derive.rs`)
- **THEN** each correction adds one calibration version and one version event, because it copies only the version in force at each time

### Requirement: FR-CAL-012 Manual nudge (configurable step) and numeric zero entry
A nudge SHALL add step·dir to Z, with Up = (0, +step) and Right = (+step, 0), and a step from `calibration.nudge_step_mm` (0.1, 0.25, 0.5, 1 or 2; default 0.5). A numeric entry SHALL set Z within ±500 mm. Each change SHALL use the correction path with a scope, and in a camera session SHALL store a `nudge` or `manual` version.

Priority: M (Must) · Milestone: M5 · Ref: 10 §6.6 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the zero is (1, −1) mm (`crates/oosst-core/src/correction.rs`)
- **THEN** a nudge up of 0.5 mm gives (1, −0.5) mm, a nudge right of 2 mm gives (3, −1) mm, a step of 0.3 mm is refused with `InvalidStep`, the entry (−4, 2.5) mm is set, and an entry of 600 mm or NaN is refused with `InvalidCoordinate`

#### Scenario: Nudge creates a version
- **WHEN** the user nudges the zero by one step to the right
- **THEN** zero x increases by calibration.nudge_step_mm and a calibration version with reason nudge is stored

#### Scenario: Numeric entry creates a version
- **WHEN** the user enters the zero (1, −1) mm in a camera session (`crates/oosst-station/src/ws_calibration_tests.rs`)
- **THEN** a version with reason `manual` and zero (1, −1) mm becomes current

#### Scenario: Zero entry in Settings during a session
- **WHEN** the user moves the zero by −1 mm in Settings while a session uses the camera and the target, and then moves the last shot to (0, 0) mm (`crates/oosst-station/tests/mpi_zero.rs`)
- **THEN** the session has the first change with the scope `from_now`, no shot moves with it, and the new zero is the zero of the last shot minus its position

#### Scenario: Zero Y while the station stores zero X
- **WHEN** the user enters zero X 3 mm in Settings, goes to the field of zero Y and types −2 before the answer of the station (`web/src/zeroFields.test.tsx`)
- **THEN** the field keeps −2 after the answer, and the station gets the zero (3, −2) mm when the field loses the focus

#### Scenario: Zero change scope
- **WHEN** a nudge up of 0.5 mm has scope `from_now`, and then a zero change moves the shot at (3, −1) mm with scope `session` (`crates/oosst-station/src/session_actor/tests.rs`)
- **THEN** the recorded shot keeps its position after the nudge and later aims move by 0.5 mm, and after the session change the shot is at (0, 0) mm with 109 tenths

#### Scenario: Nudge pad
- **WHEN** the user opens the nudge pad with `k`, nudges up, selects step 2 and scope `series`, presses Shift+ArrowRight and enters (−1.25, 3) mm (`web/e2e/ui.spec.ts`)
- **THEN** the current zero shows `0.00 / 0.50 mm`, then `2.00 / 0.50 mm`, then `-1.25 / 3.00 mm`, and the step is stored in `oosst.v1.view.calibration.nudge_step_mm`

#### Scenario: A paired browser reads the zero
- **WHEN** a paired browser opens the nudge pad during a camera session (`web/src/api.test.ts`)
- **THEN** the read of the current calibration version has the client token (FR-NET-003), as each request to the station, and the pad shows the zero of this version

### Requirement: FR-CAL-014 Retroactive application scope
A zero change SHALL apply with scope `from_now` (default), `series` or `session`, and SHALL translate and rescore the shots and samples in scope. A change of the scale, roll, orientation or version of a stored session SHALL recompute the samples in scope from the raw detections. A session without raw detections SHALL allow only a zero correction. Each change SHALL write an audit entry.

Priority: M (Must) · Milestone: M6 · Ref: 10 §6.7 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core plans a zero change of +0.5 mm in x after 13 shots in series of 10 (`crates/oosst-core/src/correction.rs`)
- **THEN** `from_now` moves no recorded shot and the samples from the cut-off time, `series` starts at shot 11, `series` after 10 shots moves only samples from the cut-off time, and `session` starts at shot 1

#### Scenario: Current-series scope recomputes from raw detections
- **WHEN** the scale or roll changes with scope current series
- **THEN** every shot and trace sample of the current series is recomputed from the stored raw detections, earlier series stay unchanged and an audit entry is written (AT-CAL-07)

#### Scenario: Restore a previous version
- **WHEN** the user applies the previous calibration version with scope whole session
- **THEN** positions and scores are equal to the values before the change

#### Scenario: Scale and roll numbers (AT-CAL-07)
- **WHEN** the scale of shot 12 of an ended session changes from 2 to 4 px/mm, or the roll changes to 10°, with scope `series` (`crates/oosst-station/src/history/recalibration.rs`)
- **THEN** shots 11 and 12 and their samples get half of their positions, or the positions turned by −10°, within 0.00001 mm, shots 1 to 10 do not change, and one `manual` version and one audit entry are stored

#### Scenario: Inverse recalibration restores the scores
- **WHEN** random raw shots are recomputed with a new zero and roll in any scope, and then with the old transform (`crates/oosst-core/src/geometry/properties.rs`)
- **THEN** shots out of scope do not change, and the positions and scores are equal to the original values

#### Scenario: Session without raw detections
- **WHEN** the user applies a roll of 2° in History to a session without raw detections (`web/e2e/recalibrate.spec.ts`)
- **THEN** the panel states that only a zero correction is possible, and the station refuses the request with 409

#### Scenario: Scope with a promoted shot
- **WHEN** a session has a promoted shot between the shots 4 and 5, and the user corrects the last shot with the scope `from_shot`
- **THEN** only the last shot moves, and a correction of the promoted shot moves the promoted shot and each shot after it in time

#### Scenario: Many restores of one session
- **WHEN** the user restores an earlier version four times for a session with version events at two times (`crates/oosst-station/src/history/recalibration.rs`)
- **THEN** each restore adds two version events, one for each time

#### Scenario: Zero change that is not stored
- **WHEN** the library refuses the write of a zero change with the scope `session` (`crates/oosst-station/src/session_actor/tests_outbox.rs`)
- **THEN** the client gets the error, the shots, the zero and the samples have their former values, and the next write stores the samples at their former place

#### Scenario: Zero changes at the same time
- **WHEN** four devices nudge the zero of a camera session by 0.5 mm to the right at the same time (`crates/oosst-station/src/ws_calibration_tests.rs`)
- **THEN** the session has four corrections of 0.5 mm, and the stored zero is 2 mm further to the right

#### Scenario: Promotion after a correction in History
- **WHEN** the user ends a session with a rejected sound at (1, 1) mm, corrects the session in History by (0.5, −0.25) mm with the scope `session`, and promotes the sound (`crates/oosst-station/src/session_actor/tests_live_metrics.rs`)
- **THEN** the new shot is at (1.5, 0.75) mm

#### Scenario: Restore in a session with a target swap
- **WHEN** a session has shots 1 to 5 on one target face and shots 6 to 12 on a second face, and the user restores a version of the first face with the scope `session` (`crates/oosst-station/src/history/recalibration.rs`)
- **THEN** the shots 1 to 5 use the restored version, and the shots 6 to 12 and their samples do not change
- **AND** a restore of that version from shot 8 is refused, because the scope has no sample of the first face

#### Scenario: Excluded shot selected
- **WHEN** the user opens the recalibration in History while an excluded shot is selected (`web/e2e/recalibrate.spec.ts`)
- **THEN** the panel shows the last valid shot, the request has no `shot_number` of the excluded shot, and the station accepts the recalibration

### Requirement: FR-CAL-015 Versioned calibration profiles per equipment and target
A calibration profile SHALL exist for each equipment profile and target. Every change SHALL append an immutable version with a reason and its parent, and SHALL make it the current version. A version SHALL name its camera and apply to that camera only. The database SHALL refuse to change or delete a version. Each aim sample and shot SHALL resolve to one version through version-change events.

Priority: M (Must) · Milestone: M6 · Ref: 10 §8–9 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station adds a `wizard` version and then a `nudge` version for an unknown equipment and target pair (`crates/oosst-station/src/history/calibration.rs`)
- **THEN** the pair gets one empty profile, the first version has no parent, the second has the first as parent and is current, both stay listed, the database refuses UPDATE and DELETE of a version, and an unknown equipment is refused

#### Scenario: Every calibration change creates a version
- **WHEN** orientation, scale, roll, zero, lens or reference pixel changes
- **THEN** the station stores a new immutable calibration version with a timestamp, a reason and its parent, and the earlier versions stay readable

#### Scenario: Aim samples are attributable to a version
- **WHEN** a calibration version changes during a session
- **THEN** the session stream records a version-change event, and each aim sample resolves to exactly one calibration version

#### Scenario: Profile per equipment and range setup
- **WHEN** a session starts with an equipment profile and a target
- **THEN** the station loads the calibration profile for that equipment and target, and creates an empty one if none exists

#### Scenario: Version change in a camera session
- **WHEN** a `nudge` version replaces the first version at frame 30 of 60 in a camera session (`crates/oosst-station/src/ws_calibration_tests.rs`)
- **THEN** the session has 2 version events, the first at t = 0, no aim chunk spans a change, both versions have samples, and the later shot resolves to the second version

#### Scenario: Import at startup
- **WHEN** the station settings file has a camera calibration with 2.5 px/mm and zero (1, −0.5) mm (`crates/oosst-station/tests/calibration_import.rs`)
- **THEN** the first start stores an `import` version without a parent with a locked scale of 2.5 px/mm, and a second start with the same values adds no version

#### Scenario: Profile endpoints
- **WHEN** a client reads the calibration profile endpoints (`crates/oosst-station/src/calibration_api.rs`)
- **THEN** the station lists the profiles, one profile, its versions in order and the current version, gives 404 for a target without a profile and 400 without a target

#### Scenario: Restore of an earlier version
- **WHEN** the user makes version 1 current again after a version 2 with another reference pixel and lens (`crates/oosst-station/src/ws_calibration_tests.rs`)
- **THEN** the station stores a `manual` version with the values of version 1 and the parent version 2, and the live samples use these values
- **AND** the values that are already current create no version, and the station refuses a running session, a profile of another equipment, an unknown version and an unknown profile

#### Scenario: Change of the current equipment
- **WHEN** the user makes another equipment profile current on a running station (`crates/oosst-station/src/ws_calibration_tests.rs`)
- **THEN** the camera path uses the current version of that equipment and the target, or no version when it has none, and the versions of the first equipment stay

#### Scenario: Selection of another camera
- **WHEN** camera A has a version with 1 px/mm, zero (1, 0) mm, roll 3° and A/V offset 3000 µs, and the user selects camera B with a calibration of 4 px/mm, changes its values, selects A, and selects B (`crates/oosst-station/src/ws_calibration_tests.rs`)
- **THEN** the current version has 4 px/mm with no zero, roll or offset, then the values of A, then the changed values of B, and a selection of the same camera adds no version

#### Scenario: Two equipment profiles and two cameras
- **WHEN** two equipment profiles have different zeros with each of two cameras, and the station starts after changes of the profile and of the camera (`crates/oosst-station/src/ws_calibration_tests.rs`)
- **THEN** the current version has the zero and the scale of the current profile with the selected camera

#### Scenario: Version of an older station
- **WHEN** the current version does not name its camera, and the station starts two times (`crates/oosst-station/src/ws_calibration_tests.rs`)
- **THEN** the first start stores the same values with the selected camera, and the second start adds no version

#### Scenario: Equipment profile without a calibration
- **WHEN** the current profile has the zero (1, 0) mm, the user selects a profile that has no version, and the station starts again (`crates/oosst-station/src/ws_calibration_tests.rs`)
- **THEN** the new profile has the scale of the camera and the zero (0, 0), and the first profile keeps its zero

#### Scenario: Zero fields after a restore
- **WHEN** the user makes an earlier version with the zero (0, 0) current again (`web/e2e/calibrationProfiles.spec.ts`)
- **THEN** the field "Zero X (mm)" of the camera preview shows 0

#### Scenario: Manual change during a session
- **WHEN** the user changes the roll in Settings while a session is running (`crates/oosst-station/src/ws_calibration_tests.rs`, `web/e2e/orientation.spec.ts`)
- **THEN** the station stores a `manual` version that applies from now, and only the roll changes
- **AND** the page shows the reason of a refused change directly below the fields

#### Scenario: Two changes at the same time
- **WHEN** one client turns the image, types a zero or selects another equipment profile, and another client changes the roll at the same time (`crates/oosst-station/src/ws_calibration_race_tests.rs`)
- **THEN** the second version starts from the first, so the current version has both values, and no value goes from the former equipment profile to the new one

#### Scenario: Version of another camera
- **WHEN** the user selects another camera and then makes a version of the first camera current again (`crates/oosst-station/src/ws_calibration_tests.rs`)
- **THEN** the station refuses it with 409 and stores no version

### Requirement: FR-CAL-016 Warnings for calibration age, target change and scale lock
The readiness check SHALL warn when the current calibration version is older than `ui.footer.calibration_age_warn_days` (default 14), when the equipment is calibrated for another target but not for this one, when no version exists, when the camera has no scale for the target at its image size, when the black of the target changed after the scale lock, or when the scale is not locked.

Priority: S (Should) · Milestone: M6 · Ref: 13 §3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the core checks a version of 15 days with the scale mode `auto` and a limit of 14 days (`crates/oosst-core/src/readiness.rs`)
- **THEN** the warnings are `old` with `age_days` 15 and `scale_not_locked`, and a locked or manual version of 14 days with a scale has no warning

#### Scenario: Target changed
- **WHEN** the camera has a locked calibration for the air pistol target and the station answers the readiness check for the air rifle target (`crates/oosst-station/tests/readiness.rs`)
- **THEN** the calibration item is `fail` with the warning `target_changed`, and for the air pistol target it is `ok` with `age_days` 0

#### Scenario: Warning text
- **WHEN** the Live view shows an old calibration of 30 days with the limit 14 (`web/e2e/readiness.spec.ts`)
- **THEN** the item is `warn` and says "The calibration is 30 days old (more than 14). Check it with the calibration wizard."

#### Scenario: No scale for the image size, or another target size
- **WHEN** the camera has no scale for the target at its image size, or the black diameter of the target changes from 59.5 mm to 30 mm after the scale lock (`crates/oosst-core/src/readiness.rs`)
- **THEN** the calibration item is `fail` with `scale_missing` or `target_size`, and the New session dialog shows it before the user creates the session

### Requirement: FR-CAL-017 Trigger as the accept action of a wizard step
In the wizard steps orientation, image quality, scale lock and roll, a shot sound SHALL accept the active step when its result is good. The scale lock SHALL then use only detections before the sound. The target SHALL be in view before the sound. When a trigger accepts nothing, the wizard SHALL show the reason. The sound SHALL NOT become a shot of the session. The user SHALL still be able to accept a step with a click.

Priority: S (Should) · Milestone: M8 · Ref: 10 §6, 13 §7.5

#### Scenario: Snapshot of the scale lock
- **WHEN** the scale lock has a result from a position near the target, and the user then holds the aim from the firing line for 3 s and dry fires
- **THEN** the station accepts and stores the scale of the firing line without a click

#### Scenario: Target not in view
- **WHEN** a shot sound comes while the gun is down
- **THEN** the step stays active, its earlier result stays, and the wizard tells that the target was not in view

#### Scenario: Result with advice
- **WHEN** a shot sound comes and the spread of the radius is more than 2 %, or a check of the image quality failed
- **THEN** the wizard does not accept the step and tells the user to follow the advice or to click Accept

#### Scenario: Noise after the trigger
- **WHEN** a second sound comes less than 1.5 s after a trigger that accepted a step
- **THEN** the wizard does not accept the next step, the sound is no tap of a tap test, and it is no calibration shot when the accepted step was the last one

### Requirement: FR-CAL-013 Live-fire hole detection with automatic zero updates
With `calibration.hole_detection.enabled` (off by default), the station SHALL find the new hole of each live shot in steady frames before and after the shot. After K holes with a high confidence it SHALL set `Z_new = Z_old + λ·median(Δ)`, Δ = hole − recorded shot, for future samples only, as a calibration version with the reason `hole`. The session SHALL show each result and each new zero.

Priority: C (Could) · Milestone: M10 · Ref: 10 §6.6a · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: New hole
- **WHEN** a 4.5 mm hole is new in the black, on the paper or on the edge of the black, and the light, the disc centre (0.3 px) and the cant (0.7°) changed at the shot
- **THEN** the hole position is within 0.35 mm and the confidence is high

#### Scenario: No clear hole
- **WHEN** no hole is new, or two holes are new, or a shadow is new
- **THEN** the result is "no change" or has a low confidence, and the zero does not change

#### Scenario: Zero step
- **WHEN** λ is 0.5, K is 3 and the last three Δ are (2, −4), (30, 59) and (3, −5) mm
- **THEN** the first two shots do not change the zero, and the third shot moves it by (1.5, −2) mm

#### Scenario: Zero error of a live session
- **WHEN** a simulated session with live shots has a zero error of (6, −4) mm and hole detection is on
- **THEN** the zero goes to the correct value without a step past it, the stored shots do not move, and the session shows the last hole and the last step

#### Scenario: Zero change between a shot and its result
- **WHEN** the zero changes after a shot, before or after its decision, and before the detector has the result
- **THEN** the zero rule uses the zero that is in the recorded position

#### Scenario: New session before the result
- **WHEN** a new session starts before the result of a shot of the last session
- **THEN** the result does not change the zero, and the new session does not show it

#### Scenario: Detection stops before the result
- **WHEN** the session ends, or the camera, the target or the calibration changes, before the frames after the shot are complete
- **THEN** the session shows the shot with the reason `not_watched`

#### Scenario: Off by default
- **WHEN** the user does not change the settings
- **THEN** the station does not compare frames and does not change the zero

#### Scenario: Large error
- **WHEN** a hole is more than the ring-8 radius from the recorded shot
- **THEN** the hole does not change the zero, and the session shows it as not used
