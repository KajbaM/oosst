## MODIFIED Requirements

### Requirement: FR-UI-001 Top bar and footer contents with warning thresholds
The UI SHALL show a top bar with the connection status and the role, and a station status footer on every view with items that include the clients, recording, camera rate, processing rate, CPU, microphone, tracking quality, drops, latency and calibration age, each with a warning level from the `ui.footer.*` thresholds.

Priority: M (Must) · Milestone: M5 · Ref: 13 §2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the diagnostics give 90 % valid tracker frames, dropped frames, 80 ms vision time, a camera at 100 fps and a calibration that is 20 days old
- **THEN** the footer shows the tracking item "90.0%" at the level `warn`, the camera rate at `ok`, the drops at `warn`, the latency at `error` (above `ui.footer.latency_warn_ms` 60 ms) and the calibration age "20 d" at `warn`, and the footer stays visible on the Diagnostics view

#### Scenario: Simulator tracking quality
- **WHEN** a simulator session sends a continuous live trace
- **THEN** the tracking item shows "100.0%" at the level `ok`

#### Scenario: Role badge
- **WHEN** a client connects
- **THEN** the top bar shows the connection status and the role badge `owner`, `coach` or `viewer` from `welcome.data.role`

### Requirement: FR-UI-002 Per-client view settings in localStorage
The UI SHALL store each view setting of a client in the localStorage of that browser under a key that starts with `oosst.v1.view.`, and SHALL use the schema default for a stored value that is not valid.

Priority: M (Must) · Milestone: M5 · Ref: 13 §1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user changes the zoom mode, the group overlay, the distance mode and the interpolated pieces in the Live view, and reloads the page
- **THEN** each localStorage key other than `oosst.v1.client_id` starts with `oosst.v1.view.`, for example `oosst.v1.view.live.zoom_mode` is `fit_9`, and after the reload the view has the stored values

#### Scenario: Invalid stored value
- **WHEN** `oosst.v1.view.live.zoom_mode` has the value `nonsense` and the page loads
- **THEN** the zoom mode is the schema default `fit_black`

### Requirement: FR-UI-003 Configurable keyboard shortcuts and a help overlay
The UI SHALL have keyboard shortcuts with default bindings, a help overlay that lists them, and an editor in the overlay that changes a binding for this browser.

Priority: M (Must) · Milestone: M5 · Ref: 13 §5.1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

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

### Requirement: FR-UI-004 Banners and toasts (devices, calibration, storage, version mismatch)
The UI SHALL show a banner for each persistent condition (a lost device, an old calibration, a storage error, a version mismatch) and a toast for each event (a rejected trigger, a pairing event).

Priority: M (Must) · Milestone: M5 · Ref: 13 §2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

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

### Requirement: FR-UI-005 Complete i18n catalogue for English
The UI SHALL take each user-visible string from the `en` catalogue in `web/src/i18n.ts`, with no hard-coded string in the components.

Priority: M (Must) · Milestone: M5 · Ref: NFR-I18N · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the catalogue key test runs
- **THEN** the catalogue has a message for each literal key that the code asks for, at least one message for each key prefix made from data, and no empty message

#### Scenario: Every visible string comes from the catalogue
- **WHEN** the i18n check scans the web source
- **THEN** it finds no user-visible string literal outside the `en` catalogue, and the check fails for a new inline string

#### Scenario: Missing key is visible
- **WHEN** a component asks for a key that the catalogue does not have
- **THEN** a unit test fails, and the UI never shows an empty string
