# Proposal: settings-survive-power-cut

## Why

A Raspberry Pi station has no battery, so a power cut is a usual event. Three of the four writers of small JSON files (app settings, camera settings, station list of the hub) replaced the file without a sync. After a power cut, such a file can be empty.

An empty camera settings file then blocked the station. A test with the real station shows this:

- Each save of the camera settings failed with "Camera settings could not be loaded", until a person deleted the file by hand.
- The current equipment profile and its calibration versions did not apply at the start.

A damaged app settings file did not block the station, but the next save deleted it without a copy.

## What Changes

- One function writes all four files: temporary file, sync, rename, sync of the folder.
- A damaged file does not stop a save. The first save moves it to `<name>.damaged.json`.
- A save of the camera settings does not hold the lock that the vision thread reads.
- The banner says that the default settings apply.

## Capabilities

### New Requirements

- `nfr-reliability`: NFR-REL-009.

## Impact

- `crates/oosst-station/src/stored_file.rs` (new), `app_settings.rs`, `camera.rs`, `hub_stations_api.rs`, `hub_pairing.rs`, `hub_discovery.rs`, `web/src/i18n.ts`.
- `docs/design/14-system-architecture.md` §10, `docs/user/troubleshooting.md`. No change of the API and of the file formats.
