## MODIFIED Requirements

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

#### Scenario: Stored start values and hub buffers
- **WHEN** the stored app settings have `station.port`, `station.open_browser` false, `network.aim_replay_buffer_s` 60 and `network.client_queue_max_mb` 8, and the station starts without `--port` (`crates/oosst-station/tests/start_settings.rs`, `crates/oosst-station/src/hub_tests.rs`)
- **THEN** the station answers on the stored port without opening a browser, the hub keeps 60 s of aim samples and 8 MB per client, and a later patch of `network.client_queue_max_mb` changes the client queue bound at once

#### Scenario: Preview JPEG quality
- **WHEN** `preview.jpeg_quality` changes from the schema default 70 to 40 (`crates/oosst-station/src/camera/platform.rs`)
- **THEN** the next encoded preview frame uses quality 40 (live), and a lower quality gives a smaller JPEG; an MJPEG camera frame goes to the preview as the camera sent it

#### Scenario: Camera driver buffers
- **WHEN** `camera.buffer_count` changes from the schema default 4 to 6 (`crates/oosst-station/src/camera/platform.rs`)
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

#### Scenario: New default after an update
- **WHEN** the station loads a settings file of 0.8.6 with each value, where `gate.radius_pct` is the former default 8 and `gate.jump_pct` is 0.9 (`crates/oosst-station/src/app_settings.rs`)
- **THEN** `gate.radius_pct` has the new default, `gate.jump_pct` stays 0.9, and the log names each key that changed

#### Scenario: Only the changed values are stored
- **WHEN** the user sets `d1.r_max_pct` to 25 in this version, and later resets it to the default (`crates/oosst-station/src/app_settings.rs`)
- **THEN** the settings file has the mark `changes_only` and only the values that differ from the defaults, the value 25 stays after a restart, and the reset removes it from the file

### Requirement: FR-SET-011 Settings import/export as JSON, validated
The system SHALL export the station settings as one JSON file and SHALL validate an imported settings file completely before it applies any part of it.

Priority: M (Must) · Milestone: M8 · Ref: 16 §7 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Export gives a versioned settings file
- **WHEN** a user exports the settings
- **THEN** the file has `schema` `oosst.settings_export.v1`, the core version, the values of the app settings layer that differ from the defaults, and the custom and imported presets, and it has the equipment profiles only when the user asked for them

#### Scenario: Export does not contain the computer-specific data
- **WHEN** a user exports the settings
- **THEN** the file has no camera device document, no `camera.device_id` and `audio.device_id`, and no pairing tokens, and an import keeps the device ids of the station

#### Scenario: An invalid file changes nothing
- **WHEN** a user imports a file with a settings value outside its schema range and a preset that the core validator refuses
- **THEN** the station answers 400 with both problems, and the settings, the presets and the profiles do not change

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

#### Scenario: Export of an older version
- **WHEN** the user imports an export of 0.8.6, which has each value and no mark `changes_only` (`crates/oosst-station/tests/settings_transfer.rs`)
- **THEN** a value that is equal to a former default takes the new default, and the other values of the file apply
