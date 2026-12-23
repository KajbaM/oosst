## MODIFIED Requirements

### Requirement: FR-SET-011 Settings import/export as JSON, validated
The system SHALL export the station settings as one JSON file and SHALL validate an imported settings file completely before it applies any part of it.

Priority: M (Must) · Milestone: M8 · Ref: 16 §7 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Export gives a versioned settings file
- **WHEN** a user exports the settings
- **THEN** the file has `schema` `oosst.settings_export.v1`, the core version, the app settings layer and the custom and imported presets, and it has the equipment profiles only when the user asked for them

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
