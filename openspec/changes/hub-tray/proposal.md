# Tray of the range hub

## Why

The tray icon of the hub has the title "OOSST station" and always shows "Ready". A computer that runs a station and the hub has two equal icons, and the icon tells nothing about the lanes.

## What Changes

- The tray of a hub has the title "OOSST range hub".
- It shows how many of the known lanes are online.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-installability`: NFR-INST-002 gets a scenario for the hub.

## Impact

`crates/oosst-station/src/tray.rs`, `tray/icon.rs`, `main.rs`, docs/14 §13. The icon and the actions do not change.
