## MODIFIED Requirements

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
- **WHEN** two browsers show the settings, and one of them changes a value or selects another equipment profile (`web/src/settingsFollow.test.tsx`)
- **THEN** the other browser shows the new values, their sources and the profile name after the next status poll, and a text that the user did not send yet stays

#### Scenario: Restore of a backup
- **WHEN** the owner restores a backup that has another current equipment profile
- **THEN** the settings show the name and the values of that profile without a reload of the page

#### Scenario: Profile of a new session
- **WHEN** the user creates a session with the profile B and then opens the settings
- **THEN** the sections show "Saved to equipment profile: B"
