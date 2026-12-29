# Start the range hub without a terminal

## Why

The hub starts only with the option `--hub` in a terminal. Most users of a range do not use a terminal.

## What Changes

- Windows: the msi adds the start menu entry "OOSST range hub", and the zip has `oosst-hub.cmd`.
- Linux: the `.deb` and the archive have a second application menu entry, "OOSST range hub".

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `hub`: new requirement FR-HUB-010.

## Impact

`packaging/`, `xtask/src/package.rs`, the installation pages and the page of the hub. The program does not change. The AppImage can have only one menu entry, so its users still use the option `--hub`.
