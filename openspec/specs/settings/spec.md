# Settings Specification

## Purpose
Requirements for settings. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: FR-SET-001 Settings UI validated by the served JSON Schema
The system SHALL satisfy this requirement: Settings UI validated by the served JSON Schema. Every key wired (coverage test).

Priority: M (Must) · Milestone: M5–M9 · Ref: 14 §6, 19 §6 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Every setting is wired
- **WHEN** the settings coverage test runs
- **THEN** each key in the served settings schema has a UI control or a documented exemption, and the test fails for a key with neither

### Requirement: FR-SET-002 Camera page with dynamic controls (slider + number +…
The system SHALL satisfy this requirement: Camera page with dynamic controls (slider + number + min/max/default/current + reset).

Priority: M (Must) · Milestone: M6 · Ref: 13 §7.1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-SET-003 Microphone page (meter, thresholds, gates, fingerprint, event log, A/V)
The system SHALL satisfy this requirement: Microphone page (meter, thresholds, gates, fingerprint, event log, A/V).

Priority: M (Must) · Milestone: M6 · Ref: 13 §7.2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-SET-004 Detection page (methods, fusion, parameters, debug preview, stats)
The system SHALL satisfy this requirement: Detection page (methods, fusion, parameters, debug preview, stats).

Priority: M (Must) · Milestone: M6 · Ref: 13 §7.3 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: D2 and D3 parameters are editable
- **WHEN** the user changes a D2 or D3 parameter in Settings, Detection
- **THEN** the station validates it against the settings schema range, applies it on the next frame and the page shows the read-back value

#### Scenario: Debug preview overlay
- **WHEN** the user selects a debug view mode on the Detection page
- **THEN** the preview shows the matching debug overlay from the station debug channel

### Requirement: FR-SET-005 Calibration page (profiles, versions, wizard, manual edit)
The system SHALL satisfy this requirement: Calibration page (profiles, versions, wizard, manual edit).

Priority: M (Must) · Milestone: M6 · Ref: 13 §7.4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-SET-008 Network page (LAN, URL/QR, pairing, clients, revoke, HTTPS)
The system SHALL satisfy this requirement: Network page (LAN, URL/QR, pairing, clients, revoke, HTTPS).

Priority: M (Must) · Milestone: M7 · Ref: 17 §2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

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
The system SHALL satisfy this requirement: Profiles, targets and presets management pages.

Priority: M (Must) · Milestone: M7–M8 · Ref: 13 §7.4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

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

Priority: M (Must) · Milestone: M8 · Ref: 16 §7 · Origin: `oosst-spec/docs/04-functional-requirements.md`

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

### Requirement: FR-SET-012 Show each setting's effective value and source layer
The system SHALL show for each setting its effective value and the layer that gives the value: the built-in default, the app settings or the current equipment profile.

Priority: S (Should) · Milestone: M8 · Ref: 14 §6 · Origin: `oosst-spec/docs/04-functional-requirements.md`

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

### Requirement: FR-SET-006 Scoring, metrics, trace and display pages
The Settings page SHALL have the scoring and metrics settings, and the target view SHALL have the trace and display settings: the metric and analysis parameters, the shot marker, the trace heading and the theme.

Priority: M (Must) · Milestone: M8 · Ref: 13 §7.4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Metrics settings form
- **WHEN** the user opens the Settings page
- **THEN** the "Metrics" form has a control for each `metrics.*` key with the schema range, and Apply stores the values in the app settings for the next session and the History recompute

#### Scenario: Analysis settings reach History
- **WHEN** the user sets `analysis.min_n_correlation` to 3 on the Settings page
- **THEN** the History correlation chart draws the regression line for a scope of 3 shots without a reload

#### Scenario: Shot marker and trace heading
- **WHEN** the user selects the fixed shot marker and a trace heading of 200 ms in the target display options
- **THEN** the shots have a fixed radius at every zoom, the newest 200 ms of the live trace have a double line width, and both values are stored for this browser

#### Scenario: Theme control
- **WHEN** the user selects the light theme in the top bar
- **THEN** the UI uses the light theme (FR-UI-006)

### Requirement: FR-SET-009 Data page (location, backups, export/import, delete)
The Settings page SHALL have a Data section with the library location and size, the backups (automatic daily backups, 7 kept, a manual backup and a restore), the settings and session file transfers, and the deletion of all sessions after a confirmation.

Priority: M (Must) · Milestone: M8 · Ref: 16 §7–8 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Location and backups
- **WHEN** the owner opens Settings → Data
- **THEN** the section shows the library path, its size, the number of sessions and the backups with their time, size and kind (automatic or manual)

#### Scenario: Daily backups
- **WHEN** the station runs on a day without an automatic backup
- **THEN** it writes one, and it keeps only the newest 7 automatic backups

#### Scenario: Backup now
- **WHEN** the owner selects "Backup now"
- **THEN** a manual backup is in the list, and it is never pruned

#### Scenario: Restore
- **WHEN** the owner restores a backup and confirms it while no session is open
- **THEN** the station first backs up the current library, then the library has the content of the backup, and History lists its sessions

#### Scenario: Restore refused during a session
- **WHEN** a session is created, running or paused
- **THEN** the restore and the delete answer 409 and nothing changes

#### Scenario: Delete all sessions
- **WHEN** the owner types `DELETE` and confirms "Delete all sessions"
- **THEN** the station backs up the library, deletes every stored session, and keeps shooters, equipment, calibration, presets, targets and settings
