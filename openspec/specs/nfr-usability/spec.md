# NFR Usability Specification

## Purpose
Usability: first-time setup, readability at a distance, keyboard access, contrast and colour-vision-safe palettes, error messages and touch targets. Narrative: `docs/design/13-ui-ux-specification.md`.

## Requirements

### Requirement: NFR-USA-001 A first-time user completes hardware setup and calibration with the…
The system SHALL satisfy this requirement: A first-time user completes hardware setup and calibration with the wizards in ≤ 20 minutes, without reading external documentation.

Priority: S (Should) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: First setup by a new user
- **WHEN** a person who has not used OOSST connects the camera and the microphone and completes the calibration wizard with the in-app texts only (`RELEASING.md`, check "First setup")
- **THEN** the person is done in 20 minutes or less, and the tester notes each step with a stop of more than 1 minute

### Requirement: NFR-USA-002 The Live view in Distance mode is readable at 3 m
The Live view in Distance mode SHALL be readable at 3 m. The last score SHALL use digits of 72 px or larger on a 15″ 1080p screen.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the last shot is 10.5 on a 1600 × 900 screen and the user presses F2
- **THEN** the "Distance view" region shows "10.5" with a computed font size of 72 px or more

#### Scenario: Score size at each screen width
- **WHEN** the Distance view shows the last score at any screen width
- **THEN** the score font size is `clamp(96px, 14vw, 180px)`, so it is never below 96 px

### Requirement: NFR-USA-003 All main actions are reachable by keyboard
The main actions SHALL be reachable by keyboard: the Tab key SHALL reach each view tab with a visible focus ring, and the session, target, replay and view actions SHALL have keyboard shortcuts. The user SHALL be able to change each shortcut, and the UI SHALL list the shortcuts.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user presses Tab in the Live view until the Settings tab has the focus, and then presses Enter
- **THEN** the focused tab has a solid outline, and the Settings view opens with the heading "Camera setup"

#### Scenario: Shortcuts are listed and configurable
- **WHEN** the user presses `?`, selects "Change shortcut: Cycle zoom modes" and presses `x`
- **THEN** the "Keyboard shortcuts" dialog lists each action with its key, `x` cycles the zoom, the binding is stored in `oosst.v1.view.ui.shortcuts`, and "Reset defaults" gives `Z` back

#### Scenario: Session actions have default keys
- **WHEN** the user opens the shortcut list with the default bindings
- **THEN** it has `P` for pause and resume, `U` for undo of the last shot, `N` for the next phase, `V` for preview mode, `Alt+N` for a new session and `Ctrl+O` to open a session from History

### Requirement: NFR-USA-004 WCAG 2.1 AA contrast
The UI SHALL meet the WCAG 2.1 AA contrast: a text colour has a contrast of at least 4.5:1 to its background in the dark and the light theme. A colour-vision-safe palette (`display.palette` `cvd_safe`, the Okabe–Ito colours without black) SHALL be available for every colour-coded visualisation.

Priority: S (Should) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the test computes the WCAG contrast of the text tokens `--n-90`, `--muted`, `--soft`, `--paper`, `--lime` and `--orange` on their background tokens in the dark and the light theme of `theme.css` (`web/src/themeTokens.test.ts`)
- **THEN** each ratio is at least 4.5:1

#### Scenario: The safe palette colours every trace colour mode
- **WHEN** the core styles a trace with `cvd_safe` in the time (preset and custom), score, group and speed colour modes (`crates/oosst-core/src/display_palette_tests.rs`, `crates/oosst-core/src/time_colors.rs`)
- **THEN** each segment, legend and gradient colour is one of the 7 `CVD_PALETTE` colours, the 5 preset time colours stay 5 different colours, and `#00ffff` changes to `#56b4e9`

#### Scenario: The user selects the safe palette
- **WHEN** the user sets "Trace palette" to `cvd_safe` with a custom interval preset that has a cyan interval (`web/e2e/ui.spec.ts` E2E-17, `web/src/TraceColorEditor.test.ts`)
- **THEN** each trace colour is one of the 7 palette colours, no cyan pixel is drawn, the interval editor offers only the 7 palette colours, and the editor shows the "nearest safe color" help text

### Requirement: NFR-USA-005 Every error message says what happened and what to do next
Each error message SHALL say what happened and what the user can do next. No failure SHALL be silent: the station SHALL report a device loss, a storage failure and a refused file to the user.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the camera link is lost with an error, the microphone link is lost, or the camera delivers 25.0 of 50 fps (`web/src/deviceBanners.test.ts`)
- **THEN** the banners read "Camera lost: Camera disconnected: the device node is gone. Reconnecting (attempt 3)… Pause the session if this takes long.", "Microphone lost: no audio for 500 ms. Reconnecting… No shots are detected." and "Camera delivers 25.0 fps of the requested 50 fps. Turn off auto-exposure priority (Exposure, Dynamic Framerate) or use a shorter exposure."

#### Scenario: A file of a newer version tells the user what to do
- **WHEN** the user imports a `.oosst` file of a newer schema version, or the station opens a newer library (`crates/oosst-station/tests/session_archive.rs`, `crates/oosst-station/src/history/tests.rs`)
- **THEN** the message contains "newer station" and nothing changes

#### Scenario: A storage failure is not silent
- **WHEN** the history writer refuses a shot write during a session (`crates/oosst-station/src/session_actor/tests.rs`)
- **THEN** the action gives an error that contains "History write failed", the session becomes `paused`, and no uncommitted shot is published

### Requirement: NFR-USA-006 Touch-friendly coach UI (hit targets ≥ 44 px) on tablets
On a touch screen (`pointer: coarse`), each interactive control of the Coach view SHALL have a hit target of 44 px or more in width and height.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the Coach view opens with all 11 panels and the shot drawer on a touch device at 1024 × 768, 768 × 1024, 1180 × 820 and 820 × 1180
- **THEN** each visible button, select, input, text area, summary, link, tab and focusable element is at least 44 × 44 px (a checkbox or radio button counts its label), and the page has no horizontal scroll

#### Scenario: Hit size token
- **WHEN** the device has a coarse pointer
- **THEN** the design token `--hit-min` is 44px, and it is 0px with a fine pointer
