# Proposal

## Why

A setting can come from the built-in default, the app settings or the current equipment profile (docs/14 §6). The Settings page shows the effective value only, so a user cannot see why a value is not the default, or why a change in one profile does not show in another (FR-SET-012). This change is a slice of `m8-analytics-history-exports-tools` (see its `audit.md`).

## What Changes

- The core computes the source layer of each leaf setting: `default`, `app` or `equipment` (`Settings::leaf_sources`).
- `GET /api/v1/settings/app` and the answer of `PATCH /api/v1/settings/app` get `sources`: one entry per leaf key whose source is not `default`.
- Each field of the generic settings form shows its source ("Default", "App settings", "Equipment profile: <name>").
- Move FR-SET-012 from the umbrella delta spec `settings` to this change, with concrete scenarios.

Requirement ids: FR-SET-012.

Out of scope:
- The calibration profile and session override layers of docs/14 §6. No settings key is stored in these layers now; docs/14 §6 gets a note.
- Source badges on the special settings panels (camera controls, detection, audio). They use their own controls.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `settings`: FR-SET-012 (ADDED).

## Impact

- `crates/oosst-core/src/settings/` (`leaf_sources`), `crates/oosst-station/src/main.rs` (the two answers), `web/src/SettingsForm.tsx`, i18n, tests.
- `oosst-spec/docs/14` §6, `docs/17` §4.2 and `docs/13` §7.4.
