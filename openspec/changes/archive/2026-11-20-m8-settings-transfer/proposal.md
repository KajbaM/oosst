# Proposal

## Why

A coach moves a station setup to a second computer, and a user keeps a copy of a working setup before an experiment (docs/16 §7, FR-SET-011). The station can export and import one preset at a time, but not the settings. This change is a slice of `m8-analytics-history-exports-tools` (see its `audit.md`).

## What Changes

- `GET /api/v1/settings/export` gives one settings file: `schema` `oosst.settings_export.v1`, the core version, the app settings layer, the custom and imported presets and, on request, the equipment profiles.
- `POST /api/v1/settings/import` validates the whole file first: the schema id, the settings against the core schema, each preset with the core validator, each equipment profile, and the role of the caller for each changed settings key. A file with a problem changes nothing and the answer lists every problem. A valid file replaces the app settings layer and adds the presets and the profiles that are not already stored.
- `?dry_run=true` validates and reports what the import would change, and changes nothing.
- The Settings page gets a "Settings file" section: Export settings (with "Include equipment profiles"), Import settings with a check, a summary and a confirmation.
- Move FR-SET-011 from the umbrella delta spec `settings` to this change, with concrete scenarios.

Requirement ids: FR-SET-011.

Out of scope:
- Session data export and import, backups and the Data page (FR-SET-009, FR-DATA-005: `m8-oosst-archive`).
- Camera device settings (`/api/v1/settings` camera document) and pairing tokens. They belong to one computer.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `settings`: FR-SET-011 (ADDED).

## Impact

- `crates/oosst-station/src/`: a settings transfer module with the two handlers, `AppSettingsStore::replace`, access table rows, tests.
- `web/src/`: `SettingsTransfer.tsx`, i18n, Vitest and Playwright tests.
- `oosst-spec/docs/16` §7 and `docs/17` (the two routes), `docs/13` §7 (the section). No core change and no stored format change.
