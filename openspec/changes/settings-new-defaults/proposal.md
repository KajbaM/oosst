## Why

The change `robust-detection` gave four detection settings a better default. The review for the release found that most users of 0.8.6 would not get them. The settings file has each setting, also each setting with its default value. So the station reads the former default as a choice of the user. A test on 2026-12-25 with a file of the released 0.8.6 confirmed this: the maximum radius stayed 25 % and not 45 %.

The same problem would come back with each later change of a default.

## What Changes

- The settings file and the settings export have only the values that differ from the defaults, with the mark `changes_only`. A new default of a later version then applies to each setting that the user did not change.
- A file without this mark is from 0.8.6 or older. When the station loads or imports it, a value that is equal to one of the four former defaults goes, and the new default applies. The log names each such key with the old and the new value.
- All other values stay.

A user who selected exactly a former default in 0.8.6 gets the new default. The file of 0.8.6 does not show the difference. The change `detection-relative-units` made the same decision for the former px values.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `settings`: FR-SET-001, new defaults after an update. FR-SET-011, the content of the export and the import of an older file.

## Impact

- `oosst-core`: `settings/migrate_defaults.rs`. `oosst-station`: `app_settings.rs`, `settings_transfer.rs`.
- The schema ids do not change. The stored settings of a session and the equipment profiles do not change.
