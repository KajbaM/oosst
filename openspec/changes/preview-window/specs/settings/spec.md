## MODIFIED Requirements

### Requirement: FR-SET-013 Settings view in groups
The Settings view SHALL show its sections in groups and one group at a time. A vertical tab list SHALL select the group with the mouse and the keyboard. The URL hash and a per-client view setting SHALL keep the selected group.

Priority: S (Should) · Milestone: M9 · Ref: 13 §7, 13 §1.1 · Origin: project owner, 2026-12-11

#### Scenario: Keyboard selects a group
- **WHEN** the user opens Settings in a new browser, focuses the "Camera" tab and presses ArrowDown, then End, then ArrowDown and ArrowUp (`web/e2e/settingsGroups.spec.ts`, `web/src/settingsGroups.test.ts`)
- **THEN** the tab list has the tabs Camera, Detection, Calibration, Sound, Scoring and display, Library and Station; the view shows the group "Camera", then "Detection" with the focus on its tab, then "Station"; only the selected tab has `tabindex` 0; the URL ends with `#settings/station` and `oosst.v1.view.settings.group` is `station`

#### Scenario: Stored group and settings link
- **WHEN** the user leaves the Settings view and opens it again, and when a browser opens `/#settings/sound`
- **THEN** the hash is removed while another view shows, the view opens again at the stored group, and the link opens the Settings view at the group "Sound"; a stored value that is not a group gives "Camera"

#### Scenario: Preview band of the vision groups
- **WHEN** the user starts the camera preview in the group "Camera" and selects the group "Detection" (`web/e2e/devices.spec.ts`)
- **THEN** the preview continues, and the debug view of the Detection group draws its overlay on it; in the groups without the preview band, the preview stream stops

#### Scenario: Advanced parameters are closed
- **WHEN** the group "Detection" opens
- **THEN** the forms "Detector parameters", "D1 · threshold blob" and "Tracking filter and camera format" are in the closed part "Advanced parameters", and a click on it shows them

#### Scenario: Narrow screen
- **WHEN** the Settings view opens at a width of 390 px
- **THEN** the tab list is a row above the group, and the page has no horizontal scroll

#### Scenario: Preview stays in view
- **WHEN** the user starts the preview in the group "Camera" and goes to each driver control and to the capture mode, with a window of 1366×768, 820×1180 and 390×844 px (`web/e2e/cameraPreview.spec.ts`)
- **THEN** the complete preview image and the control are in the window, and the control is beside or below the image

#### Scenario: Preview over a mode change
- **WHEN** the preview runs at 100 fps and the user selects 50 fps in Capture mode (`web/e2e/cameraPreview.spec.ts`)
- **THEN** the preview continues, and the page shows the delivered rate "of 50 fps"

#### Scenario: Large preview
- **WHEN** the user clicks "Full screen", and then "Open in its own window", while the preview runs, and then opens `/preview` on a window of 390×844 px (`web/e2e/cameraPreview.spec.ts`)
- **THEN** the image fills the screen or the window together with the focus bar, the stream has the camera width, the settings stay open in the first window, and `/preview` shows the selected camera

#### Scenario: New image size in the preview window
- **WHEN** `/preview` is open and the camera starts again in a mode with another image size (`web/e2e/cameraPreview.spec.ts`)
- **THEN** the frame of the preview gets the new aspect ratio
