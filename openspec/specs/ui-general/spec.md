# UI General Specification

## Purpose
General UI rules: the top bar and the footer, view settings per browser, keyboard shortcuts, banners and toasts, the message catalogue, themes and responsive layouts. Narrative: `docs/design/13-ui-ux-specification.md`.

## Requirements

### Requirement: FR-UI-001 Top bar and footer contents with warning thresholds
The UI SHALL show a top bar with the connection status and the role, and a station status footer on every view with items that include the clients, recording, camera rate, processing rate, CPU, microphone, tracking quality, drops, latency and calibration age, each with a warning level from the `ui.footer.*` thresholds.

Priority: M (Must) · Milestone: M5 · Ref: 13 §2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the diagnostics give 90 % valid tracker frames, dropped frames, 80 ms vision time, a camera at 100 fps and a calibration that is 20 days old
- **THEN** the footer shows the tracking item "90.0%" at the level `warn`, the camera rate at `ok`, the drops at `warn`, the latency at `error` (above `ui.footer.latency_warn_ms` 60 ms) and the calibration age "20 d" at `warn`, and the footer stays visible on the Diagnostics view

#### Scenario: Simulator tracking quality
- **WHEN** a simulator session sends a continuous live trace
- **THEN** the tracking item shows "100.0%" at the level `ok`

#### Scenario: Role badge
- **WHEN** a client connects
- **THEN** the top bar shows the connection status and the role badge `owner`, `coach` or `viewer` from `welcome.data.role`

#### Scenario: Input of the session
- **WHEN** a camera session, a simulator session or no session is open (`web/src/StatusFooter.test.tsx`)
- **THEN** the footer shows "CAMERA · LIVE AIM" for the camera session, "SIMULATED AIM TRACE" for the simulator session, and neither of them without a session

### Requirement: FR-UI-002 Per-client view settings in localStorage
The UI SHALL store each view setting of a client in the localStorage of that browser under a key that starts with `oosst.v1.view.`, and SHALL use the schema default for a stored value that is not valid.

Priority: M (Must) · Milestone: M5 · Ref: 13 §1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user changes the zoom mode, the group overlay, the distance mode and the interpolated pieces in the Live view, and reloads the page
- **THEN** each localStorage key other than `oosst.v1.client_id` starts with `oosst.v1.view.`, for example `oosst.v1.view.live.zoom_mode` is `fit_9`, and after the reload the view has the stored values

#### Scenario: Invalid stored value
- **WHEN** `oosst.v1.view.live.zoom_mode` has the value `nonsense` and the page loads
- **THEN** the zoom mode is the schema default `fit_black`

#### Scenario: Choices of the History charts
- **WHEN** the user selects a histogram of a metric in the Charts panel, and a value and a grouping in the Progress tab, and loads the page again (`web/e2e/analysisCharts.spec.ts`, `web/e2e/historyProgress.spec.ts`)
- **THEN** each chart has the same choices, and a stored metric that the core does not have gives the default

### Requirement: FR-UI-003 Configurable keyboard shortcuts and a help overlay
The UI SHALL have keyboard shortcuts with default bindings, a help overlay that lists them, and an editor in the overlay that changes a binding for this browser.

Priority: M (Must) · Milestone: M5 · Ref: 13 §5.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user presses `?`, selects "Change shortcut: Cycle zoom modes" and presses `x`
- **THEN** the "Keyboard shortcuts" dialog lists each action with its key, the zoom cycle has the key `X`, the binding is stored in `oosst.v1.view.ui.shortcuts`, `x` cycles the zoom and `z` does not, and "Reset defaults" gives `Z` back

#### Scenario: Default bindings
- **WHEN** the user presses `0`, `9`, `Escape`, `z`, `g`, `c` or `s` in the Live view
- **THEN** the target zooms to ring 10 or ring 9, goes back to the fit zoom, cycles the zoom mode, shows the group overlay, changes the trace colours or changes the shot scope

#### Scenario: Typing in a field
- **WHEN** the user types a shortcut key in a text or number field
- **THEN** the shortcut does not run

#### Scenario: Full-screen shortcut
- **WHEN** the user presses F11
- **THEN** the UI toggles full screen, and the help overlay lists the binding

#### Scenario: Ctrl+P opens the PDF report
- **WHEN** a session is open in History and the user presses Ctrl+P (`web/e2e/sessionExport.spec.ts`, `web/src/shortcuts.test.ts`)
- **THEN** the PDF report dialog opens; the help overlay lists Ctrl+P for the report, and in another view the key keeps its browser action

### Requirement: FR-UI-004 Banners and toasts (devices, calibration, storage, version mismatch)
The UI SHALL show a banner for each persistent condition (a lost device, an old calibration, a storage error, a version mismatch, a station clock that differs from the browser clock by 5 minutes or more) and a toast for each event (a rejected trigger, a pairing event).

Priority: M (Must) · Milestone: M5 · Ref: 13 §2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station core version differs from the UI version and the history writer reports the error "disk full"
- **THEN** the UI shows the version banner "station runs <version>" and the storage banner with "disk full", the footer recording item has the level `error`, and "Hide warning" hides the version banner only

#### Scenario: Device and calibration banners
- **WHEN** the simulated microphone disconnects, or the calibration is 20 days old
- **THEN** the UI shows the banner "Microphone lost" with "Reconnecting" until the station reconnects it, or the calibration banner "20 days old"

#### Scenario: Rejected trigger toast
- **WHEN** the station sends a `trigger` message with `accepted` false and a reason
- **THEN** the UI shows the toast "Rejected shot trigger" with the reason, and "Dismiss message" removes it

#### Scenario: Pairing toasts
- **WHEN** a client pairs, a pairing ends after 5 wrong PINs, or the owner revokes a client
- **THEN** the owner clients show a toast with the client name and the event

#### Scenario: Pairing events are private
- **WHEN** the station sends a pairing event on the `log` channel
- **THEN** only `owner` connections receive it, and each `coach` or `viewer` connection gets a `withheld` message with the same `seq` and no data

#### Scenario: Sound without a session
- **WHEN** the station sends a `trigger` message with `accepted` false and the reason code `no_session`, first without a session that waits, then while a session waits for Start (`web/e2e/ui.spec.ts`)
- **THEN** the UI shows no toast in the first case, and the toast "Rejected shot trigger" in the second case

#### Scenario: Different clocks
- **WHEN** the station clock is 3 days behind the clock of the browser, and then is correct again (`web/e2e/ui.spec.ts`, `web/src/stationClock.test.ts`)
- **THEN** the UI shows the banner "3 days behind the clock of this device", and removes it after the correction; a difference below 5 minutes shows no banner

#### Scenario: No calibration banner in the Settings view
- **WHEN** a camera session without a scale runs and the user opens Settings (`web/e2e/wizard.spec.ts`)
- **THEN** the Settings view shows no calibration banner, because it has the wizard and the state of the scale, and the Live view shows the banner

#### Scenario: Hidden banner of a condition that comes again
- **WHEN** the user hides a banner, its condition ends and comes back after 9 s, and later ends again and comes back after 10 s (`web/src/Notifications.test.tsx`)
- **THEN** the banner stays hidden the first time and shows the second time; a view that does not show the banner does not count as the end of its condition

#### Scenario: Banners of a viewer
- **WHEN** a `viewer` client is connected and the camera is lost, or the calibration is old (`web/src/pageBanners.test.ts`)
- **THEN** the UI shows the banner without "Open settings", because the role has no Settings view

#### Scenario: Two errors with the same text
- **WHEN** the station sends an error, the user dismisses the toast, and the station sends an error with the same text (`web/e2e/ui.spec.ts`)
- **THEN** the UI shows a toast again

#### Scenario: Page from before an update
- **WHEN** a page stays open during an update of the station, and the user clicks "Load the page again" on the version banner (`web/e2e/ui.spec.ts`)
- **THEN** the browser loads the page again, and the banner goes away

#### Scenario: Refused new session
- **WHEN** a session runs and a client asks for a new session (`crates/oosst-station/src/ws_command_tests.rs`)
- **THEN** only this client gets the reason of the refusal, no client gets an `error` message, and the session continues

### Requirement: FR-UI-005 Complete i18n catalogue for English
The UI SHALL take each user-visible string from the `en` catalogue in `web/src/i18n.ts`, with no hard-coded string in the components. NFR-I18N-001 gives the full catalogue rules.

Priority: M (Must) · Milestone: M5 · Ref: NFR-I18N · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the catalogue key test runs
- **THEN** the catalogue has a message for each literal key that the code asks for, at least one message for each key prefix made from data, and no empty message

#### Scenario: Every visible string comes from the catalogue
- **WHEN** the i18n check scans the web source
- **THEN** it finds no user-visible string literal outside the `en` catalogue, and the check fails for a new inline string

#### Scenario: Missing key is visible
- **WHEN** a component asks for a key that the catalogue does not have
- **THEN** a unit test fails, and the UI never shows an empty string

### Requirement: FR-UI-007 Responsive layouts
The UI SHALL have responsive layouts for a laptop (1366×768), for a tablet (Coach view in landscape and portrait, touch controls of 44 px or more, touch zoom) and for a phone viewer (390 px, one column).

Priority: M (Must) · Milestone: M7 · Ref: 13 §11 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Tablet coach layout
- **WHEN** the Coach view opens at 1024×768 or 1180×820, in landscape or portrait
- **THEN** all panels of the layout are usable without horizontal page scroll, and each touch control is at least 44 px

#### Scenario: Touch zoom
- **WHEN** the user pinches on the live target on a touch device
- **THEN** the target zooms and pans, and a double tap resets the zoom

#### Scenario: Phone viewer
- **WHEN** the UI opens at a phone width of 390 px
- **THEN** it shows the live target, the last shot and the shot table in one column, and the display controls of the target are below the target

#### Scenario: Tap on a field on a phone
- **WHEN** the user opens the New session dialog, each Settings group, Tools and a session of History on a touch screen of 390 px (`web/e2e/responsive.spec.ts`)
- **THEN** each text field and each select has a font of 16 px or more, so the browser of the phone does not zoom the page, and no page has a horizontal scroll

#### Scenario: Camera controls on a phone
- **WHEN** Settings → Camera opens at 390 px in the advanced mode (`web/e2e/settingsGroups.spec.ts`)
- **THEN** the slider of a control is wider than 150 px, and no text covers its reset button

#### Scenario: Laptop
- **WHEN** the Live view opens at 1366×768
- **THEN** the target, the control metrics, the graphs, the shot log and the session controls fit the viewport without page scroll

#### Scenario: Top bar with a running session
- **WHEN** a session runs and the user opens History at 1366×768 (`web/e2e/responsive.spec.ts`)
- **THEN** the top bar shows the session status and keeps the height that it has in the Live view, and at 768 px, 1024 px and 1180 px width it needs two rows at most

#### Scenario: Shot count in the top bar
- **WHEN** a session has sighters and practice shots, and the user opens History (`web/e2e/sighters.spec.ts`)
- **THEN** the top bar shows the shot count of the session bar, which does not include the sighters

#### Scenario: Live view of the owner on each screen size
- **WHEN** the owner opens the Live view of a running session at 1366×768, 1180×820, 1024×768, 768×1024 and 390×844 (`web/e2e/responsive.spec.ts`)
- **THEN** the page has no horizontal scroll, each metric tile and each view tab shows its full text, and the series totals and the loop panel stay on the screen

#### Scenario: Time labels of the graphs
- **WHEN** the Live graphs show an aiming trace (`web/e2e/ui.spec.ts`)
- **THEN** no time label is cut at the bottom or at the right side of a graph

#### Scenario: Actions of a long dialog
- **WHEN** the user opens the New session dialog at 1366×768 or at 390×844 (`web/e2e/responsive.spec.ts`)
- **THEN** "Create session" is in view without a scroll, the actions do not cover the field that has the focus, and an error of the request is in view

#### Scenario: Pull-down on a tablet
- **WHEN** the user pulls the page down at its top, or swipes at its edge, during a session (`web/e2e/responsive.spec.ts`)
- **THEN** the browser does not load the page again and does not open another page

#### Scenario: Low laptop screen
- **WHEN** the Live view opens at 1366×640, 1280×600 or 1280×560, the page size of a laptop screen without the bars of the browser and the desktop (`web/e2e/responsive.spec.ts`)
- **THEN** the complete target and its replay controls are in view above the footer, and the target is at least 200 px high

#### Scenario: Main controls on a phone
- **WHEN** the owner opens the Live view of a running session at 390×844 (`web/e2e/responsive.spec.ts`)
- **THEN** the sighter switch, "Next phase", Pause, End and the complete target are in view without a scroll, and "More controls" shows the other session controls

#### Scenario: Phone in landscape
- **WHEN** the Live view opens at 844×390 or 667×375 and the user scrolls to the target (`web/e2e/responsive.spec.ts`)
- **THEN** the complete target is in view

### Requirement: FR-UI-006 Dark and light themes
The UI SHALL have a dark theme and a light theme with the same semantics, with every colour of the style sheets defined once as a design token, with no text smaller than 11 px, and SHALL keep the colour-vision-safe trace palette.

Priority: S (Should) · Milestone: M8 · Ref: 13 §12 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Theme select
- **WHEN** the user selects "Light" in the Theme select of the top bar
- **THEN** the root element has `data-theme="light"`, the page background and the text use the light token values, and the choice is stored in `oosst.v1.view.ui.theme` for this browser only

#### Scenario: Default theme
- **WHEN** a browser has no stored theme or a stored value that is not valid
- **THEN** the UI uses the schema default of `display.theme`

#### Scenario: Tokens in one file
- **WHEN** a style sheet other than `web/src/theme.css` contains a colour literal
- **THEN** the token check of the web tests fails

#### Scenario: Charts follow the theme
- **WHEN** the theme changes
- **THEN** the axes and grid lines of the charts use the colours of the new theme

#### Scenario: Target canvas and palette
- **WHEN** the light theme is on
- **THEN** the target canvas keeps the target-paper colours, and the colour-vision-safe palette (`display.palette`) still changes the trace colours

#### Scenario: One overlay shadow
- **WHEN** a style sheet other than `web/src/theme.css` has a `box-shadow` that is not `inset` and not `var(--shadow-overlay)` or `var(--shadow-overlay-up)`
- **THEN** the token check of the web tests fails, and the light theme defines `--shadow-overlay` with a dark colour

#### Scenario: Text size floor
- **WHEN** a style sheet, a chart axis or a shot marker sets a text size smaller than 11 px
- **THEN** the token check of the web tests fails

#### Scenario: Colours of the charts
- **WHEN** the user changes the theme while the Live graphs show a trace (`web/e2e/ui.spec.ts`, `web/src/themeTokens.test.ts`)
- **THEN** the lines have the colours of the legend in the new theme, and each chart series has a contrast of 3:1 or more to the page and the panels in both themes

### Requirement: FR-UI-009 One control style
Each button, text or number input and select of the UI SHALL use the control height, font, padding and border of the design tokens. Controls in one row SHALL align on one line. A disabled control SHALL look different from a control in use. A table SHALL scroll inside its panel and SHALL clip no text.

Priority: S (Should) · Milestone: M9 · Ref: 13 §12

#### Scenario: Same height and font
- **WHEN** the control test opens Live, Coach, each Settings page, History and Tools at 1280×800 (`web/e2e/controlStyle.spec.ts`)
- **THEN** each visible button, input and select has the height of `--control-height` ± 1 px and the font family and size of the control tokens, and no select uses the browser font

#### Scenario: Controls of the range hub
- **WHEN** the control test opens Lanes, Results and Settings of a hub with a paired and an unpaired station (`web/e2e/hub.spec.ts`)
- **THEN** each visible button, input and select has the height and the font of the control tokens, and no button has the look of the browser

#### Scenario: History action row
- **WHEN** the user opens a saved session in History (`web/e2e/controlStyle.spec.ts`)
- **THEN** Shot group, the shot delay input with the unit µs, Apply delay, Export and Delete session are in one row, have the same height, and their top edges are within 1 px

#### Scenario: No clipped tables
- **WHEN** the History session page shows the series table of a session with 13 series at 1280×800 and at 820×1180 (`web/e2e/controlStyle.spec.ts`)
- **THEN** each header and cell text is complete, for example "MPI X", or the table scrolls inside its panel; the page has no horizontal scroll

#### Scenario: Style check
- **WHEN** a style sheet other than `web/src/theme.css` sets a height, a font size or a font family on a button, an input or a select with a literal value
- **THEN** the style check of the web tests fails

#### Scenario: Disabled controls
- **WHEN** the user opens Settings → Library, where Make current and Delete of the current equipment profile are disabled (`web/e2e/controlStyle.spec.ts`)
- **THEN** both buttons have the opacity 0.5 and the `not-allowed` cursor, and the enabled Edit button has the opacity 1

#### Scenario: Colour of the check boxes
- **WHEN** the control test opens Live, Coach, each Settings page, History and Tools (`web/e2e/controlStyle.spec.ts`)
- **THEN** each check box and each radio button has the accent colour of the theme

#### Scenario: Controls of the History charts
- **WHEN** the user opens a session in History (`web/e2e/analysisCharts.spec.ts`)
- **THEN** each label in Charts, Scope graphs and Compare sessions has the font size of its select box and a space of 6 px or more before it

#### Scenario: Undo button of a notice
- **WHEN** a session or a saved session is discarded, and the notice with the undo button shows at 1366 px and at 390 px (`web/e2e/ui.spec.ts`)
- **THEN** the undo button has the border of a button, and its text is in one line inside the button

### Requirement: FR-UI-008 Simple and advanced mode
The UI SHALL have a simple and an advanced mode, chosen per browser (`oosst.v1.view.ui_mode`, default `simple`). The simple mode SHALL hide the settings that the schema marks `advanced`, on every page, and the technical views. A Settings group without visible content SHALL have no tab. A hidden setting SHALL still apply, and its group SHALL show how many hidden settings are not the default.

Priority: S (Should) · Milestone: M9 · Ref: 13 §1

#### Scenario: Hidden parts in the simple mode
- **WHEN** the browser is in the simple mode (`web/e2e/uiMode.spec.ts`)
- **THEN** the UI hides the advanced settings, the driver details of the camera controls, the debug view, the detection method statistics, the simulator controls and the technical cards of Diagnostics

#### Scenario: Default is simple
- **WHEN** a browser with no stored mode opens Settings → Calibration (`web/e2e/uiMode.spec.ts`)
- **THEN** the page shows the basic settings and no Kalman, D2 or D3 parameter, and `oosst.v1.view.ui_mode` is `simple` after the first change of the mode switch back and forth

#### Scenario: Advanced mode shows everything
- **WHEN** the user turns on the advanced mode and reloads the page
- **THEN** every setting of the schema has a control again, and `oosst.v1.view.ui_mode` is `advanced`

#### Scenario: Hidden changed settings are visible as a count
- **WHEN** `kf.q` is not its default and the browser is in the simple mode
- **THEN** each group of the Settings view shows "Advanced settings changed: 1" (the Detection group has no tab in the simple mode) with a link that turns on the advanced mode, and the tracker uses the stored `kf.q`

#### Scenario: Live display options and Tools
- **WHEN** the browser is in the simple mode and opens the Live "Display options" panel and the Tools page, then turns on the advanced mode (`web/e2e/uiMode.spec.ts`)
- **THEN** in the simple mode each panel shows only the settings with the level `basic` in the schema, and in the advanced mode it shows all its settings again

#### Scenario: Every setting has a level
- **WHEN** the settings coverage test runs
- **THEN** it fails for a key of the served settings schema without `x-oosst-level` `basic` or `advanced`

#### Scenario: No empty tab in the simple mode
- **WHEN** the browser is in the simple mode and opens Settings, and then `/#settings/detection` (`web/e2e/uiMode.spec.ts`, `web/src/settingsGroups.test.ts`)
- **THEN** the tabs are Camera, Calibration, Sound, Library and Station, each with content, and the link shows Calibration, which has the same target tools; the advanced mode shows all seven tabs

#### Scenario: Hub settings
- **WHEN** the browser is in the simple mode and opens the Settings of the hub page, then turns on the advanced mode there (`web/e2e/hub.spec.ts`)
- **THEN** the page first hides the mDNS setting, and it shows the mDNS setting after the switch

### Requirement: FR-UI-010 Start guide for a new station
Before the first session since the station start, the Live view SHALL show a start guide while the camera, the microphone or the calibration is `fail`, or while the devices are simulated. It SHALL start a simulator demo with one click. With an open setup step, it SHALL show each step and one button for the next step. The user SHALL be able to hide it. A client that cannot create a session or run the wizard SHALL not see it.

Priority: S (Should) · Milestone: M9 · Ref: 13 §3.1

#### Scenario: Demo with one click
- **WHEN** the user of a station without a calibration selects "Try a demo" (`web/e2e/wizard.spec.ts`)
- **THEN** a session with the simulator and the preset `free_training` runs at once, the guide closes, and a notice tells what the trace, the shots and the replay show

#### Scenario: Demo on a phone
- **WHEN** the user selects "Try a demo" in a window of 390×844 px (`web/e2e/wizard.spec.ts`)
- **THEN** the page moves so that the demo notice and the full target are on the screen

#### Scenario: Demo on a laptop
- **WHEN** the demo runs in a window of 1366×768 px and has a shot (`web/e2e/wizard.spec.ts`)
- **THEN** the demo notice and the first row of the shot table are fully on the screen

#### Scenario: From the demo to the camera
- **WHEN** the user selects "End the demo and set up my camera"
- **THEN** the demo session is `ended`, and Settings → Camera shows

#### Scenario: Next step of the setup
- **WHEN** the camera and the microphone are ready and the calibration is missing
- **THEN** the guide shows two steps as done and the calibration as open, and its one setup button "Calibrate" opens Settings → Calibration

#### Scenario: Hidden guide
- **WHEN** the user selects "Hide this guide" and loads the page again
- **THEN** the guide does not show, and the readiness line of FR-PRO-003 shows

#### Scenario: Complete setup
- **WHEN** the camera, the microphone and the calibration of a real camera are `ok` or `warn`
- **THEN** the Live view shows no guide

#### Scenario: Station with simulated devices
- **WHEN** a station starts with `--simulate` and a scenario with a calibration (`web/e2e/wizard.spec.ts`)
- **THEN** the guide shows "Try a demo" and no setup steps, and the calibration item of the readiness tells that the simulated camera needs no calibration

### Requirement: FR-UI-011 The Back button and a reload keep the user in the app
Each change of the view SHALL add one step to the browser history, so the Back button of the browser returns to the view before. The address of the page SHALL name the view, so a reload and a copied link show the same view. The selection of a tool or of a settings group SHALL add no step.

Priority: S (Should) · Milestone: M9 · Ref: 13 §2

#### Scenario: Back and Forward
- **WHEN** the user opens History, Settings, Tools, Coach and Diagnostics from the Live view, and then goes back five times and forward one time (`web/e2e/browserBack.spec.ts`)
- **THEN** the app shows Coach, Tools, Settings, History and Live, and then History

#### Scenario: No step without a change of the view
- **WHEN** the user selects the History view two times, opens Settings, selects the group "Station" and goes back two times
- **THEN** the app shows History after the first step and Live after the second step

#### Scenario: Reload
- **WHEN** the user reloads the page in each view
- **THEN** the same view shows

### Requirement: FR-UI-012 High-contrast mode of the operating system
In the high-contrast mode of the operating system (`forced-colors: active`), the UI SHALL show each selected item in the selection colours of the palette, and SHALL keep the colours of legends, bars and marks. The palette SHALL select the dark or the light theme, so the charts are readable. The Theme select SHALL then be disabled with the reason, and the browser SHALL keep the stored theme.

Priority: S (Should) · Milestone: M9 · Ref: 13 §12

#### Scenario: Selected items
- **WHEN** the browser has forced colours and the user opens each main view (`web/e2e/highContrast.spec.ts`)
- **THEN** in each tab list only the selected tab has the background colour `SelectedItem`, and the current tool differs from the other tools

#### Scenario: Legends and bars
- **WHEN** the browser has forced colours
- **THEN** the entries of the trace legend, of the graph key and of the envelope legend have different colours, and the microphone level bar differs from its track

#### Scenario: Theme from the palette
- **WHEN** the stored theme is dark and the forced palette is light, then dark, and then the mode ends
- **THEN** the root element has `data-theme="light"`, then `dark`, the Theme select is disabled during the mode, and after it the stored theme shows and the select is enabled

### Requirement: FR-UI-013 Long names fit in each view
A session, shooter, equipment or lane name of the maximum length SHALL not make a view wider than the window, on a computer, a tablet and a phone, also when the name has no space. A name SHALL not cover the controls of its row.

Priority: S (Should) · Milestone: M9 · Ref: 13 §12

#### Scenario: Name of 80 characters without a space
- **WHEN** a session, a shooter and an equipment profile have such a name, and the user opens Live, Coach, History and Settings → Library in a window of 1280 px, 820 px and 390 px (`web/e2e/longNames.spec.ts`)
- **THEN** no page is wider than its window, also when a select has the name as an option, and the name in a library row does not cover the buttons
- **AND** the same is true for a History session with a lane name of 40 characters without a space, and the Coach view on a phone shows the complete title
- **AND** the hub is not wider than a window of 390 px when two stations with such a lane name have the same lane number (`web/e2e/hub.spec.ts`)

### Requirement: FR-UI-014 Browser without site data or HTTPS
When the browser refuses to store a view setting, the change SHALL apply until the page loads again, and the Diagnostics view SHALL show a warning. The pairing page SHALL then tell the reason and SHALL send no pairing and no claim request, because the browser cannot keep the key. "Copy diagnostics" SHALL also work on a page without HTTPS.

Priority: S (Should) · Milestone: M9 · Ref: 13 §12

#### Scenario: View setting without site data
- **WHEN** the browser blocks site data and the user selects the other theme (`web/e2e/restrictedBrowser.spec.ts`, `web/src/browserStorage.test.ts`)
- **THEN** the page uses the selected theme in each view, and the Browser card of the Diagnostics view has a warning

#### Scenario: Pairing without site data
- **WHEN** the browser blocks site data and the user opens the QR address of a pairing
- **THEN** the page shows "This browser blocks site data" with the correction, sends no request to the pairing or the claim route, and keeps the one-time token in the address for a reload

#### Scenario: Copy without HTTPS
- **WHEN** the page has no `navigator.clipboard` and the user clicks "Copy diagnostics"
- **THEN** the button shows "Copied", and the text can be pasted

### Requirement: FR-UI-015 An open form keeps its text
A form for a shooter, an equipment profile, a preset or a target, and the text of a coach note, SHALL keep the changes of the user when the user goes to a different view or settings group, presses Back or loads the page again. Save and Cancel SHALL end the draft. A draft SHALL stay in the browser tab and SHALL not go to the station.

Priority: S (Should) · Milestone: M9 · Ref: 13 §12

#### Scenario: New shooter
- **WHEN** the user types the name of a new shooter, opens a different settings group, goes Back and Forward, and loads the page again (`web/e2e/drafts.spec.ts`)
- **THEN** the form is open with the same text each time, and after Cancel and a reload the form is closed

#### Scenario: Preset editor
- **WHEN** the user changes a preset, opens the Live view, returns, loads the page again, cancels, and edits the preset again
- **THEN** the change stays until Cancel, the station has the old value, and the second edit starts with the stored preset

#### Scenario: End of a draft
- **WHEN** the answer of a save arrives after the user left the view, or the draft is from a different OOSST version, or the browser blocks the storage (`web/src/useDraft.test.ts`)
- **THEN** the saved form does not open again, the old draft does not count, and with blocked storage the draft stays until the page loads again
