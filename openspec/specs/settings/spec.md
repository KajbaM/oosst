# Settings Specification

## Purpose
The Settings view and the settings model: forms from the schema, the device, detection, calibration, profile, network and data pages, the About section, settings transfer and effective values. Reference: `docs/design/appendix-a-configuration-reference.md`; UI: `docs/design/13-ui-ux-specification.md` §7.

## Requirements

### Requirement: FR-SET-001 Settings UI validated by the served JSON Schema
Settings forms SHALL take the fields, ranges and defaults from the served JSON Schema and check each input with the core validator before they send it. A valid value SHALL apply when its field loses focus (a select or checkbox at once), with no Apply button. Each field SHALL show its default and range in one format. Each schema key SHALL have a control or a documented exemption.

Priority: M (Must) · Milestone: M5–M9 · Ref: 14 §6, 19 §6 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user opens the "D1 · threshold blob" form, types an even opening kernel and leaves the field, then types a valid value and leaves the field
- **THEN** the form shows the schema default and range ("Default 7. Range 0 to 50."), the core validator refuses the even kernel with an alert and the station gets no patch, and after the valid value `GET /api/v1/settings/app` has the new value; "Reset to defaults" gives the defaults of the group back

#### Scenario: One schema for the station and the UI
- **WHEN** `cargo xtask ci` runs
- **THEN** it fails when `web/src/generated/settings.schema.json` is not equal to the schema of the core settings, which the station serves

#### Scenario: Station refuses an invalid patch
- **WHEN** a client sends `PATCH /api/v1/settings/app` with `gate.min_confidence` 2
- **THEN** the station answers 400 with an error that names the maximum, and the stored settings do not change

#### Scenario: Every setting is wired
- **WHEN** the settings coverage test runs
- **THEN** each key in the served settings schema has a UI control or a documented exemption, and the test fails for a key with neither

#### Scenario: Every control has an effect
- **WHEN** the test changes each control that names a setting, on each page with settings (`web/src/settingsEffect.test.tsx`, `web/src/viewSettingsEffect.test.tsx`)
- **THEN** the new value of a station setting goes to the station, the new value of a setting of the browser stays in this browser and shows after a new start of the page, and the test fails for a setting without a control on these pages and without a named test

#### Scenario: Page before its values
- **WHEN** the user opens a settings page and the station did not answer the read of the settings yet (`web/src/settingsField.test.tsx`)
- **THEN** no field shows a problem of its value

#### Scenario: Stored start values and hub buffers
- **WHEN** the stored app settings have `station.port`, `station.open_browser` false, `network.aim_replay_buffer_s` 60 and `network.client_queue_max_mb` 8, and the station starts without `--port` (`crates/oosst-station/tests/start_settings.rs`, `crates/oosst-station/src/hub_tests.rs`)
- **THEN** the station answers on the stored port without opening a browser, the hub keeps 60 s of aim samples and 8 MB per client, and a later patch of `network.client_queue_max_mb` changes the client queue bound at once

#### Scenario: Preview JPEG quality
- **WHEN** `preview.jpeg_quality` changes from the schema default 70 to 40 (`crates/oosst-station/src/camera/platform/tests.rs`)
- **THEN** the next encoded preview frame uses quality 40 (live), and a lower quality gives a smaller JPEG; an MJPEG camera frame goes to the preview as the camera sent it

#### Scenario: Camera driver buffers
- **WHEN** `camera.buffer_count` changes from the schema default 4 to 6 (`crates/oosst-station/src/camera/platform/tests.rs`)
- **THEN** the next V4L2 capture stream opens with 6 driver buffers

#### Scenario: Preview limits of this browser
- **WHEN** this browser sets `preview.max_fps` 10 and `preview.max_width` 320 in Settings → Camera (`crates/oosst-station/tests/preview_limits.rs`, `web/e2e/previewLimits.spec.ts`)
- **THEN** the preview stream sends at most 10 frames per second, each at most 320 px wide; `max_width` 5000 gives 400; a client that shares the capture keeps its stream when the first client leaves

#### Scenario: One field style
- **WHEN** the settings field test renders a number, an enum and a boolean field of each settings page (`web/src/settingsField.test.tsx`)
- **THEN** each field uses the same component, the hint has the format "Default 7. Range 0 to 50." or, for an enum, "Default Target card." with the translated value and never the raw enum value, and a field with its default value shows no source line

#### Scenario: Reversed radius range
- **WHEN** a client sets `d1.r_min_pct` above `d1.r_max_pct`
- **THEN** the station refuses the patch with a message that names both settings, and nothing changes

#### Scenario: Typing before the answer comes
- **WHEN** the user changes a number field, leaves it, and types a second value before the station answers the first change (`web/src/pendingEdits.test.tsx`)
- **THEN** the field keeps the second value, and the station gets it when the field loses focus

#### Scenario: Quick change back
- **WHEN** the user changes a field and changes it back to the former value before the station answers the first change
- **THEN** the form sends both changes, and the station and the field have the former value

#### Scenario: Hint of a list of options
- **WHEN** a field offers a list of options, for example the image rotation (`web/src/settingsField.test.tsx`)
- **THEN** its hint shows the default ("Default 0°.") and no range

#### Scenario: Two quick changes that depend on each other
- **WHEN** the user sets the minimum radius of the disc from 0.8 % to 0.1 % and at once the maximum to 0.5 %, and the station answers the first change late (`web/src/pendingEdits.test.tsx`)
- **THEN** the browser sends the second change after the answer to the first one, the station accepts both, and a refused change does not stop the change after it

#### Scenario: Two clients change settings
- **WHEN** a tap test stores a new A/V offset, and another client changes the detection threshold before the camera, the sound input and the session have the offset (`crates/oosst-station/src/ws_settings_race_tests.rs`)
- **THEN** the camera, the sound input and the session use both new values, as `GET /api/v1/settings/app` shows them

#### Scenario: New default after an update
- **WHEN** the station loads a settings file of 0.8.6 with each value, where `gate.radius_pct` is the former default 8 and `gate.jump_pct` is 0.9 (`crates/oosst-station/src/app_settings.rs`)
- **THEN** `gate.radius_pct` has the new default, `gate.jump_pct` stays 0.9, and the log names each key that changed

#### Scenario: Only the changed values are stored
- **WHEN** the user sets `d1.r_max_pct` to 25 in this version, and later resets it to the default (`crates/oosst-station/src/app_settings.rs`)
- **THEN** the settings file has the mark `changes_only` and only the values that differ from the defaults, the value 25 stays after a restart, and the reset removes it from the file

#### Scenario: Random settings during sessions
- **WHEN** the Nightly changes random settings to random allowed values during camera sessions, starts the station again between them, and then resets all settings (`tools/random/kinds/settings.mjs`, `docs/design/19-testing-and-quality.md` §2.9)
- **THEN** each answer and each new start shows the stored values, and after the reset the station finds each shot of the simulated shooter within 1.5 mm

#### Scenario: Hold time of the trace
- **WHEN** a client changes `trace.outside_hold_ms` with `PUT /api/v1/settings/trace`, with `PATCH /api/v1/settings/app` or with an import, during a session (`crates/oosst-station/src/ws_settings_race_tests.rs`, `crates/oosst-station/src/session_actor/tests.rs`)
- **THEN** the running session uses the new value, each client gets `trace_settings`, and both routes give this value

#### Scenario: Hold time of an older station
- **WHEN** the station starts the first time with the camera settings file of 0.10.0, which has `trace.outside_hold_ms` 2200 (`crates/oosst-station/src/ws_settings_race_tests.rs`)
- **THEN** the settings document has 2200, and a later reset to the default 1500 stays after a restart

### Requirement: FR-SET-002 Camera page with dynamic controls
The camera settings SHALL show a control panel made from the control list of the selected camera: an integer control has a slider, a number input, the minimum, maximum, default and current values and a reset to the default. Each change SHALL be written to the device and read back.

Priority: M (Must) · Milestone: M6 · Ref: 13 §7.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the simulated camera of `testdata/scenarios/e2e_devices.json` is selected and the user opens Settings (E2E-08)
- **THEN** the panel shows "10 CONTROLS" with a widget for each control kind (int, bool, menu, int menu, button, bitmask), a value typed in the Brightness number input is written to the device and read back, and the value is stored and shown again after a reload

#### Scenario: Integer control row
- **WHEN** the panel shows an integer control
- **THEN** the row has a slider, a number input, the text "<minimum> – <maximum> · default <default> · current <current>" and a Reset button that sets the default

#### Scenario: Disabled control and read-back difference
- **WHEN** a control is read-only or inactive, or the device keeps another value than the requested value
- **THEN** the control is disabled with the reason, for example "Inactive while Auto Exposure is on", or the row shows an amber mark "The camera kept <actual> instead of <requested>"

#### Scenario: A value is typed slowly
- **WHEN** the user types −20 for a control with the range −64 to 64, with 200 ms between the keys (`web/src/CameraControls.test.tsx`)
- **THEN** the field shows the typed text, and the camera gets one write with −20 when the user presses Enter or leaves the field

### Requirement: FR-SET-003 Microphone page (meter, thresholds, gates, fingerprint, event log, A/V)
The Sound page SHALL have the input device, the level meter with the noise floor and trigger lines, the 5 s envelope, the threshold, the refractory time, the fire kind before teaching, "Teach live shot", "Teach dry shot" and the recent trigger decisions. The advanced mode SHALL add the A/V offset, the gates with plain names and the shot delays. The page SHALL have no fire mode select.

Priority: M (Must) · Milestone: M6 · Ref: 13 §7.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station audio status has a noise floor of −48 dBFS, a trigger of −28 dBFS, one accepted and one rejected event and a live teach run with 2 samples, and the user opens Settings → Sound (`web/e2e/audio.spec.ts`)
- **THEN** the meter shows "Noise floor −48.0 dBFS" and "Trigger −28.0 dBFS" with their markers, one accepted and one rejected candidate dot, the list "Recent trigger decisions" with "REJECTED · Too quiet (neighbour)", the teach run "Live shot: 2 of 5" with a disabled "Save", and no fire mode select

#### Scenario: Gates and thresholds apply live
- **WHEN** in the advanced mode the user clears the gate "Not much quieter than my shots" or sets "Max rise" to 4.5
- **THEN** the station settings have `shot.gates.relative_level` false or `audio.max_rise_ms` 4.5, the audio preset shows `custom`, and a value outside the schema range is not sent

#### Scenario: Simple mode
- **WHEN** the browser is in the simple mode and opens Settings → Sound (`web/e2e/audio.spec.ts`)
- **THEN** the page shows the input device, the meter, the threshold, the refractory time, "Shots before teaching count as" (Live by default, or Dry), "Teach live shot" and "Teach dry shot" with the state of each fingerprint, and no A/V offset, gate switch or shot delay

### Requirement: FR-SET-004 Detection page (methods, fusion, parameters, debug preview, stats)
The Settings page SHALL have a detection section with the fusion and method choice, the detector parameters, the debug preview and the measured cost of each detector.

Priority: M (Must) · Milestone: M6 · Ref: 13 §7.3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user selects Cascade, Single detector or Consensus and the methods in the "Detection methods" panel
- **THEN** the station stores `detector.fusion`, `detector.primary`, `detector.consensus_set`, `detector.cascade_refine` and `detector.cascade_fallback`, D4 is not offered because the station does not build it, the last voter of the consensus cannot be removed, and "Reset to defaults" gives the defaults back

#### Scenario: Detection cost
- **WHEN** the camera performance report has the detection counters of each method
- **THEN** the "Detection cost" status shows the fusion, the number of detection calls, the time per call and, per built method, the share of use and the mean time, and an alert shows the share of frames that fail the confidence gate when it is more than 30 %

#### Scenario: Fixed threshold editor
- **WHEN** the user selects the threshold mode `fixed`
- **THEN** the page shows "Dark threshold" with a slider and a number input with the schema range 0 to 255 and the default 80, a value above 255 is set to 255 on commit, and "Reset threshold to default" gives 80

#### Scenario: Refused threshold
- **WHEN** the station accepted the threshold 90 and then refuses the threshold 120, or the request fails (`web/src/useD1Threshold.test.tsx`)
- **THEN** the page shows the error and the threshold 90 again, and the next accepted change removes the error

#### Scenario: D2 and D3 parameters are editable
- **WHEN** the user changes a D2 or D3 parameter in Settings, Detection
- **THEN** the station validates it against the settings schema range, applies it on the next frame and the page shows the read-back value

#### Scenario: Debug preview overlay
- **WHEN** the user selects a debug view mode on the Detection page
- **THEN** the preview shows the matching debug overlay from the station debug channel

### Requirement: FR-SET-005 Calibration page (profiles, versions, wizard, manual edit)
Settings → Calibration SHALL show every calibration profile (equipment and target), the current values of the selected profile, its version history with the changes of each version against its parent, the manual orientation and roll edit, and the calibration wizard for the owner.

Priority: M (Must) · Milestone: M6 · Ref: 13 §7.4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station has two profiles of one camera, and the air pistol profile has the versions `wizard` and then `nudge` (`web/e2e/calibrationProfiles.spec.ts`)
- **THEN** the profile selector lists both profiles with the equipment and the target, selects the profile of the current target, and shows the scale "locked · 1.700 px/mm", the zero "0.50, -0.50 mm" and the A/V offset "12.0 ms"

#### Scenario: Version diff
- **WHEN** the user opens the newest version, whose parent has the zero (0, 0) and the scale mode `auto`
- **THEN** a table lists only the changed fields `scale.mode`, `scale.s_locked` and `zero_mm` with the values before and after, sorted by path (`web/src/calibrationDiff.test.ts`)

#### Scenario: Profile without a version
- **WHEN** the user selects a profile without a version
- **THEN** the version list tells that there are no versions yet, and no current values show

#### Scenario: One list of the versions
- **WHEN** the page shows a profile with versions
- **THEN** each version is on the page one time, with its time, its reason, the rotation, the roll and the zero, and the current version has a mark

#### Scenario: Manual edit and wizard
- **WHEN** the user applies a manual orientation and roll, or runs a wizard step (`web/e2e/orientation.spec.ts`, `web/e2e/wizard.spec.ts`)
- **THEN** each creates a calibration version of the current profile

#### Scenario: Versions of the selected profile only
- **WHEN** the user selects another profile and the station answers late (`web/src/lateAnswers.test.tsx`)
- **THEN** the versions of the former profile go at once, so that "Restore" cannot send a version of another profile

### Requirement: FR-SET-008 Network page (LAN, URL/QR, pairing, clients, revoke, HTTPS)
Settings SHALL have a Network page for the owner only. The page SHALL show the LAN access and mDNS toggles, the URLs with a QR code and its address selection, the pairing, and the paired clients with Revoke. The page SHALL show no HTTPS control until FR-NET-007 is implemented.

Priority: M (Must) · Milestone: M7 · Ref: 17 §2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Page content for the owner
- **WHEN** the owner opens Settings → Network
- **THEN** the page shows the LAN access toggle, the mDNS toggle, the URLs with a QR code, the QR code address selection, "Add device" with a role choice, and the paired clients with role, last seen, latency and Revoke

#### Scenario: URLs in rank order
- **WHEN** LAN access is on and the station has the Wi-Fi address `192.168.100.9` with the default route and the `docker0` address `172.17.0.1`
- **THEN** `GET /api/v1/network` lists `http://192.168.100.9:<port>/` before `http://172.17.0.1:<port>/`, and each entry of `addresses` names its interface and its kind

#### Scenario: Owner selects the QR code address
- **WHEN** the owner selects `http://192.168.100.9:<port>/` in "QR code address"
- **THEN** the station stores `network.qr_host` `192.168.100.9` without a restart, and the URL QR code and the next pairing QR code use that address

#### Scenario: Automatic QR code address
- **WHEN** the owner selects "Automatic"
- **THEN** the station stores `network.qr_host` `null`, and the QR codes use the first URL of the rank order

#### Scenario: Selected address not available
- **WHEN** `network.qr_host` names a host that the station does not have now
- **THEN** `GET /api/v1/network` has `qr_host_available` false, the QR codes use the first URL of the rank order, and the page shows a note with the stored host

#### Scenario: Invalid QR host value
- **WHEN** a settings update sets `network.qr_host` to a value that is not an IPv4 address or a valid host name, or that has a port
- **THEN** the station refuses the update with a validation error, and the stored value does not change

#### Scenario: Pairing from the page
- **WHEN** the owner presses "Add device" and chooses `viewer`
- **THEN** the page shows the PIN, the QR code and the remaining time, and it closes the pairing panel when a client pairs or the time ends

#### Scenario: Page for other roles
- **WHEN** a `coach` or `viewer` client opens Settings
- **THEN** the Network section is not shown

#### Scenario: HTTPS control
- **WHEN** FR-NET-007 is not implemented
- **THEN** the page shows no HTTPS control, because no control may exist without a working backend (A11)

### Requirement: FR-SET-007 Profiles, targets and presets management pages
Settings SHALL have management pages for profiles (shooters and equipment), presets and targets. The built-in presets and targets SHALL be read-only, with copy and export. The user SHALL edit and delete the custom presets and targets, and SHALL import a preset.

Priority: M (Must) · Milestone: M7–M8 · Ref: 13 §7.4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Profiles pages
- **WHEN** the user opens Settings → Profiles
- **THEN** the user can create, edit and archive shooters, and create, edit and select equipment profiles

#### Scenario: Presets page
- **WHEN** the user opens Settings → Presets
- **THEN** the page lists the built-in presets as read-only and the custom presets as editable, with copy, edit, delete, import and export

#### Scenario: Targets page
- **WHEN** the user opens Settings → Targets
- **THEN** the page lists the built-in targets as read-only with a rendered preview and Copy and Export, and the custom targets with Edit and Delete (FR-SCO-008)

### Requirement: FR-SET-011 Settings import/export as JSON, validated
The system SHALL export the station settings as one JSON file and SHALL validate an imported settings file completely before it applies any part of it.

Priority: M (Must) · Milestone: M8 · Ref: 16 §7 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Export gives a versioned settings file
- **WHEN** a user exports the settings
- **THEN** the file has `schema` `oosst.settings_export.v1`, the core version, the values of the app settings layer that differ from the defaults, and the custom and imported presets, and it has the equipment profiles only when the user asked for them

#### Scenario: Export does not contain the computer-specific data
- **WHEN** a user exports the settings
- **THEN** the file has no camera device document, no `camera.device_id`, `audio.device_id` and `av_offset_us`, and no pairing tokens, and an import keeps these values of the station

#### Scenario: An invalid file changes nothing
- **WHEN** a user imports a file with a settings value outside its schema range and a preset that the core validator refuses
- **THEN** the station answers 400 with both problems, and the settings, the presets and the profiles do not change

#### Scenario: A list of the file is not a list
- **WHEN** a user imports a file whose `presets` or `equipment` is an object or a text (`crates/oosst-station/src/settings_transfer_tests.rs`)
- **THEN** the station answers 400 with this problem, and does not ignore the presets or the profiles without a message

#### Scenario: A valid file replaces the settings and adds the presets
- **WHEN** a coach imports a valid file
- **THEN** the app settings layer is the layer of the file, each preset of the file that is not stored with the same document is added as an imported preset, and the answer gives the counts

#### Scenario: The role limits apply to the import
- **WHEN** a coach imports a file that changes a setting that only the owner can change
- **THEN** the station answers 403 and nothing changes

#### Scenario: A dry run reports and changes nothing
- **WHEN** the user checks a file before the import
- **THEN** the station gives the problems or the changed settings keys and the presets and profiles to add, and nothing changes

#### Scenario: The Settings page imports after a confirmation
- **WHEN** the user selects a valid settings file on the Settings page
- **THEN** the page shows the summary of the dry run, and the import starts only after the user confirms it

#### Scenario: Profile of an older station
- **WHEN** a file has an equipment profile with a former key, for example `lens.k1`, and the user imports the file
- **THEN** the station converts or removes the former key and imports the other values of the profile

#### Scenario: Second import of the same file
- **WHEN** the first import stored a profile with the name `X (imported)`, and the user imports the same file again
- **THEN** the station adds no profile

#### Scenario: Two stations exchange their files again and again
- **WHEN** two stations each have a profile `Pistol` with other values, and each one imports the export of the other one four times (`crates/oosst-station/src/settings_transfer_tests.rs`)
- **THEN** each station has `Pistol` and `Pistol (imported)`, because a profile with the same values and the same name without the ending of an import is not new

#### Scenario: New name of an imported profile
- **WHEN** a profile of the file has the name of a stored profile with other values, and the names `A (imported)` and `A (imported 2)` are in the file or in the library
- **THEN** the new name is `A (imported 3)`, and no profile gets a second ending

#### Scenario: File with thousands of profiles
- **WHEN** a file with 5000 profiles comes to a station with 5000 profiles
- **THEN** the check needs less than 20 s in a test build, and it does not run on a thread of the web server

#### Scenario: Same item two times in one file
- **WHEN** a file has the same new preset or the same new equipment profile two times (`crates/oosst-station/src/settings_transfer_tests.rs`)
- **THEN** the station adds it once and counts the other one as skipped

#### Scenario: Export of an older version
- **WHEN** the user imports an export of 0.8.6, which has each value and no mark `changes_only` (`crates/oosst-station/tests/settings_transfer.rs`)
- **THEN** a value that is equal to a former default takes the new default, and the other values of the file apply

#### Scenario: Tap test and import
- **WHEN** a station has the A/V offset 12 ms from a tap test, and the user imports a file of a station without a tap test (`crates/oosst-station/src/settings_transfer_tests.rs`)
- **THEN** the A/V offset of the station and of its calibration versions stays 12 ms

#### Scenario: Microphone of a profile
- **WHEN** the user exports the equipment profiles, and the current profile has a selected microphone
- **THEN** the profile in the file has no `audio.device_id`, and an import of an older file with one removes it

### Requirement: FR-SET-012 Show each setting's effective value and source layer
The system SHALL show for each setting its effective value and the layer that gives the value: the built-in default, the app settings or the current equipment profile.

Priority: S (Should) · Milestone: M8 · Ref: 14 §6 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Default value
- **WHEN** no layer sets `metrics.followthrough_ms`
- **THEN** the settings answer has no `sources` entry for the key, and the form shows the source "Default"

#### Scenario: App settings value
- **WHEN** the app settings set `metrics.followthrough_ms` to 700
- **THEN** `sources["metrics.followthrough_ms"]` is `app`, and the form shows the source "App settings"

#### Scenario: Equipment profile value
- **WHEN** the current equipment profile sets `d1.threshold`
- **THEN** `sources["d1.threshold"]` is `equipment` even when the app settings also set the key, and the form shows "Equipment profile" with the profile name

#### Scenario: Reset to default
- **WHEN** the user resets a key and no layer sets it any more
- **THEN** the key has no `sources` entry and the form shows "Default"

#### Scenario: Change in another browser
- **WHEN** two browsers show the settings, and one of them changes a value or selects another equipment profile (`web/src/settingsFollow.test.tsx`, `web/src/viewLoads.test.tsx`)
- **THEN** the other browser shows the new values, also the threshold of the Detection page, their sources and the profile name after the next status poll, and a text that the user did not send yet stays

#### Scenario: Restore of a backup
- **WHEN** the owner restores a backup that has another current equipment profile
- **THEN** the settings show the name and the values of that profile without a reload of the page

#### Scenario: Profile of a new session
- **WHEN** the user creates a session with the profile B and then opens the settings
- **THEN** the sections show "Saved to equipment profile: B"

### Requirement: FR-SET-006 Scoring, metrics, trace and display pages
The Settings page SHALL have the scoring and metrics settings, and the target view SHALL have the trace and display settings: the metric and analysis parameters, the shot marker, the trace heading and the theme.

Priority: M (Must) · Milestone: M8 · Ref: 13 §7.4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Metrics settings form
- **WHEN** the user opens the Settings page
- **THEN** the "Metrics" form has a control for each `metrics.*` key with the schema range, and Apply stores the values in the app settings for the next session, and the page says that a stored session keeps its metric settings (FR-MET-002)

#### Scenario: Analysis settings reach History
- **WHEN** the user sets `analysis.min_n_correlation` to 3 on the Settings page
- **THEN** the History correlation chart draws the regression line for a scope of 3 shots without a reload

#### Scenario: Shot marker and trace heading
- **WHEN** the user selects the fixed shot marker and a trace heading of 200 ms in the target display options
- **THEN** the shots have a fixed radius at every zoom, the newest 200 ms of the live trace have a double line width, and both values are stored for this browser

#### Scenario: Theme control
- **WHEN** the user selects the light theme in the top bar
- **THEN** the UI uses the light theme (FR-UI-006)

#### Scenario: Object setting of numbers
- **WHEN** the user sets "Speed weight" of the release quality weights to 3 in the Metrics form and selects Apply (`web/e2e/settingsEffect.spec.ts`, `web/src/settingFields.test.ts`)
- **THEN** the form shows nine number inputs with their schema defaults, the patch sets the whole `metrics.release_quality_weights` object with `v` 3, a part that is not a number is refused by the core validator, and Reset gives `v` 6 back

### Requirement: FR-SET-009 Data page (location, backups, export/import, delete)
The Settings page SHALL have a Data section with the library location and size, the free space, the backups (the automatic daily backups of FR-DATA-006, a manual backup, a restore and a delete), the settings and session file transfers, and the deletion of all sessions after a confirmation.

Priority: M (Must) · Milestone: M8 · Ref: 16 §7–8 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Location and backups
- **WHEN** the owner opens Settings → Data
- **THEN** the section shows the library path, its size, the number of sessions and the backups with their time, size and kind (automatic or manual)

#### Scenario: Daily backups
- **WHEN** the station runs on a day without an automatic backup
- **THEN** it writes one, and it keeps only the newest `storage.backups_keep` automatic backups (default 7)

#### Scenario: Backup now
- **WHEN** the owner selects "Backup now"
- **THEN** a manual backup is in the list, and it is never pruned

#### Scenario: Restore
- **WHEN** the owner restores a backup and confirms it while no session is open
- **THEN** the station first backs up the current library, then the library has the content of the backup, and History lists its sessions

#### Scenario: Delete a backup
- **WHEN** the owner deletes a backup and confirms it, also while a session is open (`crates/oosst-station/src/history/backups.rs`, `crates/oosst-station/tests/data_page.rs`, `web/e2e/dataPage.spec.ts`)
- **THEN** only this backup goes away, a name that is not a backup in the list answers 404, and after the delete of the automatic backup of the day the running station writes no other one on this day

#### Scenario: Restore refused during a session
- **WHEN** a session is created, running or paused
- **THEN** the restore and the delete answer 409 and nothing changes

#### Scenario: Delete all sessions
- **WHEN** the owner types `DELETE` and confirms "Delete all sessions"
- **THEN** the station backs up the library, deletes every stored session, and keeps shooters, equipment, calibration, presets, targets and settings
- **AND** the sessions go away in one write, so a failure or a power loss leaves all of them (`crates/oosst-station/src/history/backups.rs`)

#### Scenario: Session starts during the request
- **WHEN** a client starts a session after the station checked a restore or a delete request (`fr_set_009_the_actor_refuses_a_library_job_during_a_session`)
- **THEN** the station refuses the job with 409, and the library does not change

#### Scenario: Restore during the undo window of a discard
- **WHEN** the owner restores a backup or deletes all sessions while the undo window of a discarded session is open
- **THEN** the station closes the discarded session, and the end of its undo window deletes nothing in the new library

#### Scenario: Restore with selected sensors
- **WHEN** a backup has the selected sensor A, the user then forgets A and selects B, and restores the backup (`crates/oosst-station/tests/sensors.rs`)
- **THEN** the station opens A and closes B at once, without a new start

### Requirement: FR-SET-010 About and diagnostics
The Diagnostics view SHALL have an About section with the versions, the licence with its text, the source of this version (AGPL-3.0-or-later §13), and the third-party licences when installed, and SHALL offer the diagnostics bundle (FR-DATA-008), the log level and the latency test.

Priority: S (Should) · Milestone: M9 · Ref: 14 §11 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a client opens the Diagnostics view (`web/e2e/about.spec.ts`)
- **THEN** the About section shows the station version, "AGPL-3.0-or-later" as a link to `/api/v1/about/license`, and the source link of `Cargo.toml` `repository`, or the advice to ask the operator when the build names none

#### Scenario: About routes
- **WHEN** a client requests `GET /api/v1/about`, `/api/v1/about/license` and `/api/v1/about/third-party` (`crates/oosst-station/tests/about.rs`)
- **THEN** the about data has the version, the core version, the library schema, the licence and the repository `https://github.com/KajbaM/oosst` (`21` A-REL-1), the licence text is the AGPL, and the third-party text answers 200 only when the installation has `THIRD_PARTY_LICENSES.txt`, else 404

#### Scenario: Turn of the tablet
- **WHEN** Diagnostics is open and the window changes from 820×1180 to 1180×820 (`web/src/DiagnosticsView.test.ts`)
- **THEN** the Browser card and the copied diagnostics have the viewport 1180×820 after the next read

#### Scenario: Log level applies at once
- **WHEN** the owner changes `station.log_level` from `info` to `debug` in the Station settings form or with `PATCH /api/v1/settings/app` (`crates/oosst-station/tests/about.rs`)
- **THEN** the station diagnostics show `log_level` `debug` at once, without a restart (apply `live`)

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

#### Scenario: Selected tab on a narrow screen
- **WHEN** a link, a reload or the stored group opens the group "Station" at a width of 390 px, and then the group changes to "Camera" and to "Scoring and display" (`web/e2e/settingsGroups.spec.ts`)
- **THEN** the row of tabs scrolls, so that the complete tab of the selected group is on the screen each time

#### Scenario: Preview stays in view
- **WHEN** the user starts the preview in the group "Camera" and goes to each driver control and to the capture mode, with a window of 1366×768, 820×1180 and 390×844 px (`web/e2e/cameraPreview.spec.ts`)
- **THEN** the complete preview image and the control are in the window, and the control is beside or below the image

#### Scenario: Preview over a mode change
- **WHEN** the preview runs at 100 fps and the user selects 50 fps in Capture mode (`web/e2e/cameraPreview.spec.ts`)
- **THEN** the preview continues, and the page shows the delivered rate "of 50 fps"

#### Scenario: Fast mode selections
- **WHEN** the user selects 50 fps, and then 25 fps and 100 fps while the first change still runs (`web/e2e/cameraPreview.spec.ts`)
- **THEN** the page sends 50 fps and then 100 fps, one at a time, and shows 100 fps

#### Scenario: Large preview
- **WHEN** the user clicks "Full screen", and then "Open in its own window", while the preview runs, and then opens `/preview` on a window of 390×844 px (`web/e2e/cameraPreview.spec.ts`)
- **THEN** the image fills the screen or the window together with the focus bar, the stream has the camera width, the settings stay open in the first window, and `/preview` shows the selected camera

#### Scenario: Camera selected while the preview window is open
- **WHEN** `/preview` is open without a selected camera, and the user then selects a camera in the first window (`web/src/PreviewPage.test.tsx`)
- **THEN** `/preview` shows the picture of that camera within 5 s

#### Scenario: New image size in the preview window
- **WHEN** `/preview` is open and the camera starts again in a mode with another image size (`web/e2e/cameraPreview.spec.ts`)
- **THEN** the frame of the preview gets the new aspect ratio

### Requirement: FR-SET-014 The calibration settings start with the target in use
The calibration settings and the readiness check SHALL use the target of the current or last session. When the station has no session, they SHALL use the target of the last session that this browser created. A target that the user selects in the settings, or in the New session dialog before "Calibrate", SHALL stay selected in the settings until the next session.

Priority: S (Should) · Milestone: M9 · Ref: 13 §7.5

#### Scenario: Target of the last session
- **WHEN** the last session has the 10 m air rifle target and the user opens Settings → Calibration (`web/e2e/live.spec.ts`)
- **THEN** the target of the scale lock is the 10 m air rifle target, and the readiness check asks for this target

#### Scenario: Station without a session
- **WHEN** the station has no session and the last session of this browser had the 50 m rifle target (`web/e2e/live.spec.ts`)
- **THEN** the calibration settings and the readiness check use the 50 m rifle target

#### Scenario: Calibrate from the New session dialog
- **WHEN** the user selects the 50 m rifle target in the New session dialog and presses "Calibrate" (`web/e2e/live.spec.ts`)
- **THEN** the calibration settings show the 50 m rifle target, also after the user opened the Live view in between
