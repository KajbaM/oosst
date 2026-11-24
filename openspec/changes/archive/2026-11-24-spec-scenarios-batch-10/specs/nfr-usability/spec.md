## MODIFIED Requirements

### Requirement: NFR-USA-004 WCAG 2.1 AA contrast
The UI SHALL meet the WCAG 2.1 AA contrast: a text colour has a contrast of at least 4.5:1 to its background in the dark and the light theme. A colour-vision-safe palette (`display.palette` `cvd_safe`, the Okabe–Ito colours without black) SHALL be available for every colour-coded visualisation.

Priority: S (Should) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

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

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the camera link is lost with an error, the microphone link is lost, or the camera delivers 25.0 of 50 fps (`web/src/deviceBanners.test.ts`)
- **THEN** the banners read "Camera lost: Camera disconnected: the device node is gone. Reconnecting (attempt 3)… Pause the session if this takes long.", "Microphone lost: no audio for 500 ms. Reconnecting… No shots are detected." and "Camera delivers 25.0 fps of the requested 50 fps. Turn off auto-exposure priority (Exposure, Dynamic Framerate) or use a shorter exposure."

#### Scenario: A file of a newer version tells the user what to do
- **WHEN** the user imports a `.oosst` file of a newer schema version, or the station opens a newer library (`crates/oosst-station/tests/session_archive.rs`, `crates/oosst-station/src/history/tests.rs`)
- **THEN** the message contains "newer station" and nothing changes

#### Scenario: A storage failure is not silent
- **WHEN** the history writer refuses a shot write during a session (`crates/oosst-station/src/session_actor/tests.rs`)
- **THEN** the action gives an error that contains "History write failed", the session becomes `paused`, and no uncommitted shot is published
