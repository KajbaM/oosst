# NFR Usability Specification

## Purpose
Usability: first-time setup, readability at a distance, keyboard access, contrast and colour-vision-safe palettes, error messages and touch targets. Narrative: `docs/design/13-ui-ux-specification.md`.

## Requirements

### Requirement: NFR-USA-001 First setup in 20 minutes or less
The wizards and the in-app texts SHALL let a first-time user complete the hardware setup and the calibration in 20 minutes or less, without external documentation.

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

#### Scenario: A skip link goes to the main content
- **WHEN** the user presses Tab once at the start of the page in each of the six views, and then presses Enter (`web/e2e/keyboard.spec.ts`)
- **THEN** the link "Skip to main content" shows with the focus ring, the focus goes to the start of the view content, the next Tab goes to a control outside the top bar, and the address does not change

#### Scenario: Each control shows the focus ring and nothing keeps the focus
- **WHEN** the user presses Tab from the start of the page through each of the six views and each of the seven Settings groups, in the dark and in the light theme (`web/e2e/keyboard.spec.ts`)
- **THEN** each focused element has a solid outline of at least 2 px in the colour of `--c-amber-50`, the focus leaves the page at the end, and Shift+Tab goes through the same controls in the reverse order

#### Scenario: The focus ring has contrast
- **WHEN** the test computes the contrast of `--c-amber-50` on `--surface`, `--panel`, `--n-07` and `--n-10` in both themes (`web/src/themeTokens.test.ts`)
- **THEN** each ratio is at least 3:1

#### Scenario: Arrow keys move in a tab list
- **WHEN** a view tab has the focus and the user presses ArrowRight, End, ArrowRight, ArrowLeft and Home (`web/e2e/keyboard.spec.ts`)
- **THEN** the focus and the selection go to Coach, Diagnostics, Live, Diagnostics and Live, and each tab stays in the Tab order; the session panel tabs, the scope graph tabs, the preset editor tabs and the target editor tabs use the same keys

#### Scenario: A dialog takes and keeps the focus
- **WHEN** the user opens the New session dialog, the Keyboard shortcuts dialog, the end-of-session summary or the History delete confirmation with the keyboard, presses Tab and Shift+Tab more often than the dialog has controls, and presses Escape (`web/e2e/keyboard.spec.ts`)
- **THEN** the focus goes into the dialog (the session name, the first control, or Cancel of a delete), stays in it, the dialog closes, and the focus goes back to the control that opened it, or to the start of the main content when that control is gone

#### Scenario: A required decision has no Escape
- **WHEN** the Target change dialog of a session shows and the user presses Escape (`web/src/keyboard.test.ts`)
- **THEN** the dialog stays open with the focus in it, because the session waits for the shooter to confirm the new target or to skip

#### Scenario: Start focus of the Target change dialog
- **WHEN** the Target change dialog opens and it has no button for the scale lock, for example for a coach (`web/src/keyboard.test.ts`)
- **THEN** the focus is on "Confirm", or on the title while "Confirm" is not available, and never on "Skip", because the station cannot score shots without a scale

#### Scenario: A confirmation in the page takes the focus
- **WHEN** the user presses Enter on "Delete all sessions" in Settings → Station and then presses Escape (`web/e2e/keyboard.spec.ts`)
- **THEN** the confirmation text field has the focus, Escape closes the confirmation without a delete, and the button has the focus again

### Requirement: NFR-USA-004 WCAG 2.1 AA contrast
The UI SHALL meet the WCAG 2.1 AA contrast: a text colour has a contrast of at least 4.5:1 to its background in the dark and the light theme. A field border SHALL have a contrast of at least 3:1 to the field and to its surroundings. A colour-vision-safe palette (`display.palette` `cvd_safe`, the Okabe–Ito colours without black) SHALL be available for every colour-coded visualisation.

Priority: S (Should) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the test computes the WCAG contrast of the text token of each CSS rule on the background token of the same rule, or on `--n-10-3`, `--panel`, `--surface` and `--surface-raised` when the rule has no background, in the dark and the light theme (`web/src/themeTokens.test.ts`)
- **THEN** each ratio is at least 4.5:1

#### Scenario: The rendered text of the main views
- **WHEN** the test opens Live, Coach, History, Diagnostics, each settings group and each tool in the dark and the light theme, and reads the colour and the background of each visible text that is not in a disabled control (`web/e2e/contrast.spec.ts`)
- **THEN** each ratio is at least 4.5:1, or 3:1 for text of 24 px or more and for bold text of 18.66 px or more, and each text on a canvas has a background of its own

#### Scenario: The safe palette colours every trace colour mode
- **WHEN** the core styles a trace with `cvd_safe` in the time (preset and custom), score, group and speed colour modes (`crates/oosst-core/src/display_palette_tests.rs`, `crates/oosst-core/src/time_colors.rs`)
- **THEN** each segment, legend and gradient colour is one of the 7 `CVD_PALETTE` colours, the 5 preset time colours stay 5 different colours, and `#00ffff` changes to `#56b4e9`

#### Scenario: The user selects the safe palette
- **WHEN** the user sets "Trace palette" to `cvd_safe` with a custom interval preset that has a cyan interval (`web/e2e/ui.spec.ts` E2E-17, `web/src/TraceColorEditor.test.ts`)
- **THEN** each trace colour is one of the 7 palette colours, no cyan pixel is drawn, the interval editor offers only the 7 palette colours, and the editor shows the "nearest safe color" help text

#### Scenario: The borders of the fields
- **WHEN** the test opens Live, the New session form, Coach, History, Diagnostics, each settings group and each tool in the dark and the light theme, and reads the border of each visible select, text area and text or number input that is not disabled (`web/e2e/contrast.spec.ts`)
- **THEN** each border is at least 1 px wide and has a contrast of at least 3:1 to the field and to the background around the field, and no component style sheet sets another border colour (`web/src/themeTokens.test.ts`)

#### Scenario: The History overlay uses the safe palette
- **WHEN** the user shows all traces of a session with 4 shots in History (`web/e2e/traceOverlay.spec.ts`)
- **THEN** the legend shows the first 4 colours of `CVD_PALETTE` in their order, and the canvas has pixels of each of the 4 colours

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

#### Scenario: An error message looks like an error
- **WHEN** a component shows an error message, for example when the read of a comparison fails (`web/src/errorStyle.test.ts`)
- **THEN** a style rule gives the message the colour and the mark of an error

#### Scenario: A failed read does not show "Loading"
- **WHEN** the read of the shooters, the equipment profiles, the presets, the camera modes or the camera controls fails (`web/src/lateAnswers.test.tsx`)
- **THEN** the page shows the error, and no text says that the page still loads the data

#### Scenario: A camera that is not connected before a session
- **WHEN** no session runs, no capture runs and the user removes the selected camera (`crates/oosst-station/tests/readiness.rs`, `web/src/readiness.test.ts`)
- **THEN** the camera item of the readiness is `fail` with `present` false, and its line shows "The camera is lost. Connect it again."

#### Scenario: The reason of a preview without a picture
- **WHEN** a client opens the preview of a camera that is not connected, is in use, or has no access rights for the user of the station (`crates/oosst-station/tests/preview_limits.rs`, `web/src/CameraPreview.test.ts`)
- **THEN** the preview answers 503 with the reason, and the Camera page and the preview window show "OOSST cannot use the camera." and the reason

### Requirement: NFR-USA-006 Touch-friendly coach UI (hit targets ≥ 44 px) on tablets
On a touch screen (`pointer: coarse`), each interactive control of the Coach view SHALL have a hit target of 44 px or more in width and height.

Priority: M (Must) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the Coach view opens with all 11 panels and the shot drawer on a touch device at 1024 × 768, 768 × 1024, 1180 × 820 and 820 × 1180
- **THEN** each visible button, select, input, text area, summary, link, tab and focusable element is at least 44 × 44 px (a checkbox or radio button counts its label), and the page has no horizontal scroll

#### Scenario: Hit size token
- **WHEN** the device has a coarse pointer
- **THEN** the design token `--hit-min` is 44px, and it is 0px with a fine pointer

### Requirement: NFR-USA-007 User guide for non-technical users
The release SHALL include a user guide with a quick start, install pages per supported OS, hardware and setup pages, use pages for each main view, troubleshooting, FAQ, glossary and safety, written in ASD-STE100 for shooters and coaches without technical knowledge.

Priority: M (Must) · Milestone: M9 · Ref: 20 M9 · Origin: project owner request, 2026-11-20

#### Scenario: Quick start
- **WHEN** a new user with a supported camera and microphone follows `docs/user/quick-start.md`
- **THEN** they get a scored shot without other help, and each step has one action and its expected result

#### Scenario: Troubleshooting
- **WHEN** no shots are detected
- **THEN** the troubleshooting page has that symptom with its causes and fixes in order of likelihood

#### Scenario: Writing check
- **WHEN** a pull request changes a page in `docs/user/`
- **THEN** the page follows `docs/user/STYLE.md`, and the link check of CI finds no broken link

### Requirement: NFR-USA-008 In-app help is available offline
Each main view SHALL have a Help link that opens its user guide page. The station SHALL serve the guide from the binary, with no outbound network call (A14). The address `/help/` SHALL open the first page of the guide.

Priority: S (Should) · Milestone: M9 · Ref: 13 §1 · Origin: project owner request, 2026-11-20

#### Scenario: Help link
- **WHEN** the user selects Help in the Calibration view
- **THEN** the browser opens `/help/setup/calibration.html` from the station, with no network access needed

#### Scenario: Address without a page name
- **WHEN** the user opens `/help` or `/help/`
- **THEN** the station redirects the browser to `/help/index.html`

### Requirement: NFR-USA-009 A view shows only the current data
A view that reads data from the station SHALL show only the data of its current subject, for example the selected session or camera. It SHALL ignore a late answer. It SHALL show an error when a read fails, and SHALL remove this error after the next good answer. A view that reads again and again SHALL wait for an answer before the next read.

Priority: S (Should) · Milestone: M9 · Ref: 13 §1.2

#### Scenario: Another subject
- **WHEN** a view changes its subject while a read runs, and the answer of the former subject arrives later (`web/src/useLoad.test.ts`)
- **THEN** no render shows data of the former subject, and the station gets an abort of the former read

#### Scenario: A failed poll and then a good poll
- **WHEN** one read of the paired clients fails in Settings → Network, and the next read works (`web/src/viewLoads.test.tsx`)
- **THEN** the page shows the error after the first read and no error after the second read

#### Scenario: Slow station
- **WHEN** the station needs 20 s for the list of the devices (`web/src/viewLoads.test.tsx`)
- **THEN** the page sends one request, and the next request goes out 5 s after the answer

#### Scenario: No answer
- **WHEN** a read gets no answer for 30 s, for example because the station lost its power (`web/src/useLoad.test.ts`)
- **THEN** the view shows an error, and a view that reads again and again starts the next read

#### Scenario: No answer to the status poll
- **WHEN** a read of the station status or of the settings in the status poll gets no answer for 30 s (`web/src/stationStatusPoll.test.tsx`)
- **THEN** the poll goes on, and the status footer and the settings show the new values after the next good answer

#### Scenario: No answer to a settings section
- **WHEN** the read of a settings section gets no answer for 30 s (`web/src/settingsFollow.test.tsx`)
- **THEN** the section shows an error, the station gets an abort of the read, and the next read and the next change of a setting do not wait for it

#### Scenario: Command during a poll
- **WHEN** the answer of a command arrives while a poll runs (`web/src/useLoad.test.ts`)
- **THEN** the view shows the answer of the command, and the older answer of the poll does not replace it

### Requirement: NFR-USA-010 A failed first read starts again
The page SHALL read the data of a view again within 5 s after a failed read, until it gets an answer or the view closes. This applies to each view, and to the mode of the station (hub or lane), the session and the shot list. A failed read SHALL NOT stop another read. The page SHALL show the error, and SHALL NOT show the name of another target in place of missing data.

Priority: S (Should) · Milestone: M9 · Ref: 13 §1.2

#### Scenario: Target face
- **WHEN** the first two reads of the target face fail (`web/e2e/firstReads.spec.ts`)
- **THEN** the Live view shows an error, and the target and the trace show after the next read, without a reload of the page

#### Scenario: Lists of the New session dialog
- **WHEN** the reads of the targets and the modes fail while the dialog is open, and a later read works (`web/src/NewSessionDialog.test.tsx`)
- **THEN** the dialog shows the error first, and then it shows both lists without the error

#### Scenario: Page of a hub
- **WHEN** a browser opens a range hub and the first read of the mode fails (`web/src/hub/stationMode.test.ts`)
- **THEN** the page tells that the station does not answer, and it shows the page of the hub after the next read

#### Scenario: Name of the target
- **WHEN** the list of the targets is not available and a session with an air rifle target runs (`web/e2e/firstReads.spec.ts`)
- **THEN** the page shows the name of the air rifle target

#### Scenario: Any view
- **WHEN** a read of a view fails, also when the view reads its data only one time (`web/src/useLoad.test.ts`)
- **THEN** the view shows the error, it reads again, and a good answer removes the error and ends the reads

#### Scenario: Recorded shot
- **WHEN** the read of a recorded shot or of a non-shot episode fails in History or in the shot drawer of the Coach view (`web/src/recordedLoads.test.tsx`)
- **THEN** the view shows the error, and shows the trace after the next good read without a new selection

#### Scenario: Settings section
- **WHEN** the first read of a settings section fails, for example of the tracking or the trace settings (`web/src/settingsFollow.test.tsx`)
- **THEN** the section shows the error, and shows its fields without the error after the next good read

#### Scenario: Preview window
- **WHEN** the first read of the preview window fails (`web/src/PreviewPage.test.tsx`)
- **THEN** the window shows the error, and shows the camera image after the next good read without a press of "Try again"

### Requirement: NFR-USA-011 A number field takes a decimal comma
Each number field SHALL accept a decimal comma that the user types or pastes, and SHALL show a decimal point in its place. The field SHALL NOT drop the comma without a message, because the value is then wrong by a factor of 10 or more. This SHALL NOT depend on the language of the browser.

Priority: M (Must) · Milestone: M9 · Ref: 13 §1

#### Scenario: Comma from a keyboard
- **WHEN** the user types `4,5` and then `-1,25` in a number field of a browser with English texts (`web/e2e/tools.spec.ts`)
- **THEN** the field has the values 4.5 and -1.25

#### Scenario: Comma in a longer text
- **WHEN** the keyboard of a phone or a paste gives `7,25` in one step (`web/e2e/tools.spec.ts`)
- **THEN** the field has the value 7.25

### Requirement: NFR-USA-012 The mouse wheel does not change a value
The mouse wheel SHALL scroll the page when the pointer is on a number field, also when the field has the focus. The wheel SHALL NOT change the value of the field.

Priority: M (Must) · Milestone: M9 · Ref: 13 §1

#### Scenario: Wheel over the selected field
- **WHEN** a number field has the focus, the pointer is on it, and the user turns the wheel (`web/e2e/tools.spec.ts`)
- **THEN** the page scrolls, and the field keeps its value
