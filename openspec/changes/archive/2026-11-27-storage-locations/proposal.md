# Proposal

## Why

`station.portable` and `station.data_dir` were in the settings schema, but no part of the station read them (A10). docs/16 §2 and NFR-INST-003 ask for a portable mode that keeps everything next to the executable; it was not implemented.

## What Changes

- New `locations.rs` resolves the settings folder and the library folder once at start (assumption A-PORT-1, docs/21):
  - `--portable`, or a file `portable` beside the executable (for an AppImage, beside the AppImage file): the settings files and the library go to `data/` beside the executable.
  - `station.portable` in the stored settings: only the library goes there, so the user can turn it off again.
  - `station.data_dir`: the library goes to that folder; it wins over the portable folder.
  - The `OOSST_*_PATH` variables win over all.
- Settings → Data storage shows "Library folder" and the portable switch (after a restart).
- The Linux install guide describes portable use.

## Capabilities

### Modified Capabilities

- `nfr-installability`: NFR-INST-003.

## Impact

Station `locations.rs` (new), `main.rs`, `cli.rs`, `app_settings.rs`, `camera.rs`, `history/mod.rs`, test `locations.rs`; web `settingFields.ts`, `i18n.ts`, `settingsCoverage.test.ts`; docs/16 §2, docs/21 A-PORT-1, `docs/user/install/linux.md`.
